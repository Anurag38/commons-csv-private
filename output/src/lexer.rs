use std::io::BufRead;

use crate::constants::{BACKSPACE, CR, CRLF, END_OF_STREAM, FF, LF, TAB, UNDEFINED};
use crate::error::{CsvError, Result};
use crate::extended_buffered_reader::ExtendedBufferedReader;
use crate::format::CSVFormat;
use crate::token::{Token, TokenType};

/// Sentinel char used to disable optional features (escape/quote/comment).
/// Mirrors Java's `Lexer.DISABLED = '￾'`.
const DISABLED: char = '\u{fffe}';

/// Lexer that tokenises a CSV input stream according to a `CSVFormat`.
///
/// Mirrors Java's `org.apache.commons.csv.Lexer`.
pub struct Lexer<R: BufRead> {
    reader: ExtendedBufferedReader<R>,
    delimiter: char,
    escape: char,
    quote_char: char,
    comment_start: char,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    /// The first end-of-line sequence seen (CRLF / LF / CR).
    first_eol: Option<String>,
}

impl<R: BufRead> Lexer<R> {
    /// Create a new `Lexer` reading from `reader` with the given `format`.
    pub fn new(format: CSVFormat, reader: ExtendedBufferedReader<R>) -> Self {
        Lexer {
            delimiter: format.get_delimiter(),
            escape: map_none_to_disabled(format.get_escape_character()),
            quote_char: map_none_to_disabled(format.get_quote_character()),
            comment_start: map_none_to_disabled(format.get_comment_marker()),
            ignore_surrounding_spaces: format.get_ignore_surrounding_spaces(),
            ignore_empty_lines: format.get_ignore_empty_lines(),
            reader,
            first_eol: None,
        }
    }

    /// Create a new `Lexer` from a borrowed `CSVFormat` (zero-copy bench path).
    pub fn new_ref(format: &CSVFormat, reader: ExtendedBufferedReader<R>) -> Self {
        Lexer {
            delimiter: format.get_delimiter(),
            escape: map_none_to_disabled(format.get_escape_character()),
            quote_char: map_none_to_disabled(format.get_quote_character()),
            comment_start: map_none_to_disabled(format.get_comment_marker()),
            ignore_surrounding_spaces: format.get_ignore_surrounding_spaces(),
            ignore_empty_lines: format.get_ignore_empty_lines(),
            reader,
            first_eol: None,
        }
    }

    /// Return the first end-of-line sequence encountered.
    pub fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Read the next token into `token`.
    /// Mirrors Java's `nextToken(Token)`.
    pub fn next_token(&mut self, token: &mut Token) -> Result<()> {
        // get the last read char (required for empty line detection)
        let mut last_char = self.reader.get_last_char();

        // read the next char and set eol
        let mut c = self.reader.read()?;
        // Note: readEndOfLine swallows LF if c == CR
        let mut eol = self.read_end_of_line(c)?;

        // empty line detection: eol AND (last char was EOL or beginning)
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = TokenType::EOF;
                    return Ok(());
                }
            }
        }

        // did we reach eof during the last iteration already?
        if self.is_end_of_file(last_char) || (!self.is_delimiter(last_char) && self.is_end_of_file(c)) {
            token.token_type = TokenType::EOF;
            return Ok(());
        }

        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            match self.reader.read_line()? {
                None => {
                    token.token_type = TokenType::EOF;
                    return Ok(());
                }
                Some(line) => {
                    let comment = line.trim().to_string();
                    token.content.push_str(&comment);
                    token.token_type = TokenType::COMMENT;
                    return Ok(());
                }
            }
        }

        // important: make sure a new char gets consumed in each iteration
        while token.token_type == TokenType::INVALID {
            // ignore whitespaces at beginning of a token
            if self.ignore_surrounding_spaces {
                while self.is_whitespace(c) && !eol {
                    c = self.reader.read()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if self.is_delimiter(c) {
                token.token_type = TokenType::TOKEN;
            } else if eol {
                token.token_type = TokenType::EORECORD;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token)?;
            } else if self.is_end_of_file(c) {
                token.token_type = TokenType::EOF;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
            }
        }
        Ok(())
    }

    /// Parse a simple (non-encapsulated) token.
    fn parse_simple_token(&mut self, token: &mut Token, mut ch: i32) -> Result<()> {
        loop {
            if self.read_end_of_line(ch)? {
                token.token_type = TokenType::EORECORD;
                break;
            } else if self.is_end_of_file(ch) {
                token.token_type = TokenType::EOF;
                token.is_ready = true;
                break;
            } else if self.is_delimiter(ch) {
                token.token_type = TokenType::TOKEN;
                break;
            } else if self.is_escape(ch) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    // unexpected char after escape — append escape char + following char literally
                    let esc_ch = char::from_u32(ch as u32).unwrap_or('\u{fffd}');
                    let last = self.reader.get_last_char();
                    let last_ch = char::from_u32(last as u32).unwrap_or('\u{fffd}');
                    token.content.push(esc_ch);
                    token.content.push(last_ch);
                } else {
                    let c = char::from_u32(unescaped as u32).unwrap_or('\u{fffd}');
                    token.content.push(c);
                }
                ch = self.reader.read()?;
            } else {
                let c = char::from_u32(ch as u32).unwrap_or('\u{fffd}');
                token.content.push(c);
                ch = self.reader.read()?;
            }
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }

        Ok(())
    }

    /// Parse an encapsulated (quoted) token.
    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<()> {
        let start_line_number = self.get_current_line_number();
        loop {
            let c = self.reader.read()?;

            if self.is_escape(c) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    let esc_ch = char::from_u32(c as u32).unwrap_or('\u{fffd}');
                    let last = self.reader.get_last_char();
                    let last_ch = char::from_u32(last as u32).unwrap_or('\u{fffd}');
                    token.content.push(esc_ch);
                    token.content.push(last_ch);
                } else {
                    let ch = char::from_u32(unescaped as u32).unwrap_or('\u{fffd}');
                    token.content.push(ch);
                }
            } else if self.is_quote_char(c) {
                let ahead = self.reader.look_ahead()?;
                if self.is_quote_char(ahead) {
                    // doubled quote -> literal quote
                    let next = self.reader.read()?;
                    let ch = char::from_u32(next as u32).unwrap_or('\u{fffd}');
                    token.content.push(ch);
                } else {
                    // closing quote reached; skip whitespace to delimiter/EOF/EOL
                    loop {
                        let nc = self.reader.read()?;
                        if self.is_delimiter(nc) {
                            token.token_type = TokenType::TOKEN;
                            return Ok(());
                        } else if self.is_end_of_file(nc) {
                            token.token_type = TokenType::EOF;
                            token.is_ready = true;
                            return Ok(());
                        } else if self.read_end_of_line(nc)? {
                            token.token_type = TokenType::EORECORD;
                            return Ok(());
                        } else if !self.is_whitespace(nc) {
                            return Err(CsvError::Io(std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                format!(
                                    "(line {}) invalid char between encapsulated token and delimiter",
                                    self.get_current_line_number()
                                ),
                            )));
                        }
                    }
                }
            } else if self.is_end_of_file(c) {
                return Err(CsvError::Io(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    format!(
                        "(startline {}) EOF reached before encapsulated token finished",
                        start_line_number
                    ),
                )));
            } else {
                let ch = char::from_u32(c as u32).unwrap_or('\u{fffd}');
                token.content.push(ch);
            }
        }
    }

    /// Handle an escape sequence. The escape char has just been read.
    /// Returns the unescaped char as i32, or END_OF_STREAM if the following char
    /// is unexpected (caller appends escape + following char literally).
    /// Throws on EOF after escape.
    pub fn read_escape(&mut self) -> Result<i32> {
        let ch = self.reader.read()?;
        match ch {
            _ if ch == 'r' as i32 => Ok(CR as i32),
            _ if ch == 'n' as i32 => Ok(LF as i32),
            _ if ch == 't' as i32 => Ok(TAB as i32),
            _ if ch == 'b' as i32 => Ok(BACKSPACE as i32),
            _ if ch == 'f' as i32 => Ok(FF as i32),
            _ if ch == CR as i32
                || ch == LF as i32
                || ch == FF as i32
                || ch == TAB as i32
                || ch == BACKSPACE as i32 =>
            {
                Ok(ch)
            }
            END_OF_STREAM => Err(CsvError::Io(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "EOF whilst processing escape sequence",
            ))),
            _ => {
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    // unexpected char — signal with END_OF_STREAM
                    Ok(END_OF_STREAM)
                }
            }
        }
    }

    /// Greedily consume \r\n / \r / \n; record first_eol.
    /// Returns true if `ch` is a line terminator.
    pub fn read_end_of_line(&mut self, ch: i32) -> Result<bool> {
        if ch == CR as i32 && self.reader.look_ahead()? == LF as i32 {
            // consume the LF
            self.reader.read()?;
            if self.first_eol.is_none() {
                self.first_eol = Some(CRLF.to_string());
            }
        }
        if self.first_eol.is_none() {
            if ch == LF as i32 {
                self.first_eol = Some(LF.to_string());
            } else if ch == CR as i32 {
                self.first_eol = Some(CR.to_string());
            }
        }
        Ok(ch == LF as i32 || ch == CR as i32)
    }

    pub fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    pub fn close(&mut self) {
        self.reader.close();
    }

    pub fn get_current_line_number(&self) -> u64 {
        self.reader.get_current_line_number()
    }

    pub fn get_character_position(&self) -> u64 {
        self.reader.get_position()
    }

    // --- predicates ---

    pub fn is_whitespace(&self, ch: i32) -> bool {
        if ch < 0 { return false; }
        let c = char::from_u32(ch as u32).unwrap_or('\0');
        !self.is_delimiter(ch) && c.is_whitespace()
    }

    pub fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    pub fn is_end_of_file(&self, ch: i32) -> bool {
        ch == END_OF_STREAM
    }

    pub fn is_delimiter(&self, ch: i32) -> bool {
        ch == self.delimiter as i32
    }

    pub fn is_escape(&self, ch: i32) -> bool {
        self.escape != DISABLED && ch == self.escape as i32
    }

    pub fn is_quote_char(&self, ch: i32) -> bool {
        self.quote_char != DISABLED && ch == self.quote_char as i32
    }

    pub fn is_comment_start(&self, ch: i32) -> bool {
        self.comment_start != DISABLED && ch == self.comment_start as i32
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.delimiter as i32
            || (self.escape != DISABLED && ch == self.escape as i32)
            || (self.quote_char != DISABLED && ch == self.quote_char as i32)
            || (self.comment_start != DISABLED && ch == self.comment_start as i32)
    }

    pub fn get_reader_last_char(&self) -> i32 {
        self.reader.get_last_char()
    }
}

fn map_none_to_disabled(c: Option<char>) -> char {
    c.unwrap_or(DISABLED)
}

fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end().len();
    s.truncate(trimmed_len);
}
