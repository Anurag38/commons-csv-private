// Port of Lexer.java

use std::io::{self, Read};
use crate::constants::{BACKSPACE, CR, END_OF_STREAM, FF, LF, TAB, UNDEFINED};
use crate::format::CSVFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};
use crate::CsvError;

/// Sentinel value: maps null/None characters to this to avoid conflict with END_OF_STREAM (-1).
/// Java uses '￾' (65534) which in i32 is 65534.
const DISABLED: i32 = 0xFFFE;

/// Tokenizer for CSV input. Ports Lexer.java.
pub struct Lexer<R: Read> {
    delimiter: i32,
    escape: i32,
    quote_char: i32,
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    pub(crate) reader: ExtendedBufferedReader<R>,
    first_eol: Option<String>,
}

impl<R: Read> Lexer<R> {
    pub fn new(format: &CSVFormat, reader: ExtendedBufferedReader<R>) -> Self {
        Lexer {
            delimiter: format.get_delimiter() as i32,
            escape: map_null_to_disabled(format.get_escape_character()),
            quote_char: map_null_to_disabled(format.get_quote_character()),
            comment_start: map_null_to_disabled(format.get_comment_marker()),
            ignore_surrounding_spaces: format.get_ignore_surrounding_spaces(),
            ignore_empty_lines: format.get_ignore_empty_lines(),
            reader,
            first_eol: None,
        }
    }

    pub fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Returns the next token, filling `token`. Mirrors Java Lexer.nextToken().
    pub fn next_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        // get the last read char (required for empty line detection)
        let mut last_char = self.reader.get_last_char();

        // read the next char and set eol
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // empty line detection: eol AND (last char was EOL or beginning)
        if self.ignore_empty_lines {
            while eol && is_start_of_line(last_char) {
                // go on char ahead...
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                // reached end of file without any content (empty line at the end)
                if is_end_of_file(c) {
                    token.token_type = TokenType::Eof;
                    // don't set token.is_ready here because no content
                    return Ok(());
                }
            }
        }

        // did we reach eof during the last iteration already? EOF
        if is_end_of_file(last_char) || (!self.is_delimiter(last_char) && is_end_of_file(c)) {
            token.token_type = TokenType::Eof;
            // don't set token.is_ready here because no content
            return Ok(());
        }

        if is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line()?;
            match line {
                None => {
                    token.token_type = TokenType::Eof;
                    // don't set token.is_ready here because no content
                    return Ok(());
                }
                Some(l) => {
                    let comment = l.trim().to_string();
                    token.content.push_str(&comment);
                    token.token_type = TokenType::Comment;
                    return Ok(());
                }
            }
        }

        // important: make sure a new char gets consumed in each iteration
        while token.token_type == TokenType::Invalid {
            // ignore whitespaces at beginning of a token
            if self.ignore_surrounding_spaces {
                while self.is_whitespace(c) && !eol {
                    c = self.reader.read()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            // ok, start of token reached: encapsulated, or token
            if self.is_delimiter(c) {
                // empty token return TOKEN("")
                token.token_type = TokenType::Token;
            } else if eol {
                // empty token return EORECORD("")
                token.token_type = TokenType::EoRecord;
            } else if self.is_quote_char(c) {
                // consume encapsulated token
                self.parse_encapsulated_token(token)?;
            } else if is_end_of_file(c) {
                // end of file return EOF()
                token.token_type = TokenType::Eof;
                token.is_ready = true; // there is data at EOF
            } else {
                // next token must be a simple token
                self.parse_simple_token(token, c)?;
            }
        }
        Ok(())
    }

    /// Parses a simple (non-encapsulated) token. Mirrors Java parseSimpleToken().
    fn parse_simple_token(&mut self, token: &mut Token, mut ch: i32) -> Result<(), CsvError> {
        loop {
            if self.read_end_of_line(ch)? {
                token.token_type = TokenType::EoRecord;
                break;
            } else if is_end_of_file(ch) {
                token.token_type = TokenType::Eof;
                token.is_ready = true; // There is data at EOF
                break;
            } else if self.is_delimiter(ch) {
                token.token_type = TokenType::Token;
                break;
            } else if self.is_escape(ch) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    // unexpected char after escape
                    token.content.push(ch as u8 as char);
                    token.content.push(self.reader.get_last_char() as u8 as char);
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap_or('\u{FFFD}'));
                }
                ch = self.reader.read()?; // continue
            } else {
                token.content.push(char::from_u32(ch as u32).unwrap_or('\u{FFFD}'));
                ch = self.reader.read()?; // continue
            }
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }

        Ok(())
    }

    /// Parses an encapsulated (quoted) token. Mirrors Java parseEncapsulatedToken().
    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let start_line_number = self.get_current_line_number();
        loop {
            let c = self.reader.read()?;

            if self.is_escape(c) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    // unexpected char after escape
                    token.content.push(c as u8 as char);
                    token.content.push(self.reader.get_last_char() as u8 as char);
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap_or('\u{FFFD}'));
                }
            } else if self.is_quote_char(c) {
                let next_char = self.reader.look_ahead()?;
                if self.is_quote_char(next_char) {
                    // double encapsulator -> add single encapsulator to token
                    let c2 = self.reader.read()?;
                    token.content.push(char::from_u32(c2 as u32).unwrap_or('\u{FFFD}'));
                } else {
                    // token finish mark (encapsulator) reached: ignore whitespace till delimiter
                    loop {
                        let c2 = self.reader.read()?;
                        if self.is_delimiter(c2) {
                            token.token_type = TokenType::Token;
                            return Ok(());
                        } else if is_end_of_file(c2) {
                            token.token_type = TokenType::Eof;
                            token.is_ready = true; // There is data at EOF
                            return Ok(());
                        } else if self.read_end_of_line(c2)? {
                            token.token_type = TokenType::EoRecord;
                            return Ok(());
                        } else if !self.is_whitespace(c2) {
                            // error: invalid char between token and next delimiter
                            return Err(CsvError::Parse(format!(
                                "(line {}) invalid char between encapsulated token and delimiter",
                                self.get_current_line_number()
                            )));
                        }
                    }
                }
            } else if is_end_of_file(c) {
                // error condition (end of file before end of token)
                return Err(CsvError::Parse(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line_number
                )));
            } else {
                // consume character
                token.content.push(char::from_u32(c as u32).unwrap_or('\u{FFFD}'));
            }
        }
    }

    /// Handles escape sequences. Returns the unescaped char as i32,
    /// or END_OF_STREAM if the char is not a recognized escape (available via getLastChar()).
    fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read()?;
        match ch {
            c if c == b'r' as i32 => Ok(CR as i32),
            c if c == b'n' as i32 => Ok(LF as i32),
            c if c == b't' as i32 => Ok(TAB as i32),
            c if c == b'b' as i32 => Ok(BACKSPACE as i32),
            c if c == b'f' as i32 => Ok(FF as i32),
            c if c == CR as i32 => Ok(c),
            c if c == LF as i32 => Ok(c),
            c if c == FF as i32 => Ok(c),
            c if c == TAB as i32 => Ok(c),
            c if c == BACKSPACE as i32 => Ok(c),
            c if c == END_OF_STREAM => Err(CsvError::Parse("EOF whilst processing escape sequence".into())),
            c => {
                // Check for meta-characters
                if self.is_meta_char(c) {
                    Ok(c)
                } else {
                    // indicate unexpected char - available from reader.get_last_char()
                    Ok(END_OF_STREAM)
                }
            }
        }
    }

    /// Greedily accepts \n, \r and \r\n as end of line. Consumes the LF if \r\n.
    /// Returns true if the given character is a line terminator.
    pub fn read_end_of_line(&mut self, ch: i32) -> Result<bool, CsvError> {
        let mut ch = ch;
        if ch == CR as i32 && self.reader.look_ahead()? == LF as i32 {
            // consume the LF
            ch = self.reader.read()?;
            // Save EOL state
            if self.first_eol.is_none() {
                self.first_eol = Some("\r\n".to_string());
            }
        }
        // Save EOL state here
        if self.first_eol.is_none() {
            if ch == LF as i32 {
                self.first_eol = Some("\n".to_string());
            } else if ch == CR as i32 {
                self.first_eol = Some("\r".to_string());
            }
        }
        Ok(ch == LF as i32 || ch == CR as i32)
    }

    pub fn get_current_line_number(&self) -> u64 {
        self.reader.get_current_line_number()
    }

    pub fn get_character_position(&self) -> u64 {
        self.reader.get_position()
    }

    pub fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    pub fn is_delimiter(&self, ch: i32) -> bool {
        ch == self.delimiter
    }

    fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    pub fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    pub fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    pub fn is_whitespace(&self, ch: i32) -> bool {
        !self.is_delimiter(ch) && char::from_u32(ch as u32).map(|c| c.is_whitespace()).unwrap_or(false)
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.delimiter || ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    pub fn close(&mut self) {
        self.reader.close();
    }
}

fn map_null_to_disabled(c: Option<char>) -> i32 {
    match c {
        None => DISABLED,
        Some(ch) => ch as i32,
    }
}

fn is_start_of_line(ch: i32) -> bool {
    ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
}

fn is_end_of_file(ch: i32) -> bool {
    ch == END_OF_STREAM
}

fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end().len();
    s.truncate(trimmed_len);
}
