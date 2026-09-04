use std::io::Read;
use crate::constants::{
    END_OF_STREAM, UNDEFINED, CR, LF, FF, TAB, BACKSPACE,
};
use crate::error::CsvError;
use crate::format::CSVFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};

/// DISABLED sentinel: used when escape/quote/comment are not set.
/// Maps to '￾' (U+FFFE), same as Java Lexer.DISABLED.
const DISABLED: i32 = 0xFFFE;

/// Lexer for CSV input.
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    delimiter: i32,
    escape: i32,
    quote_char: i32,
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    first_eol: Option<String>,
}

impl<R: Read> Lexer<R> {
    pub fn new(reader: ExtendedBufferedReader<R>, format: CSVFormat) -> Self {
        let escape = format.escape_character().map(|c| c as i32).unwrap_or(DISABLED);
        let quote_char = format.quote_character().map(|c| c as i32).unwrap_or(DISABLED);
        let comment_start = format.comment_marker().map(|c| c as i32).unwrap_or(DISABLED);
        Lexer {
            reader,
            delimiter: format.delimiter() as i32,
            escape,
            quote_char,
            comment_start,
            ignore_surrounding_spaces: format.ignore_surrounding_spaces(),
            ignore_empty_lines: format.ignore_empty_lines(),
            first_eol: None,
        }
    }

    /// Return the next token.
    pub fn next_token<'a>(&mut self, token: &'a mut Token) -> Result<&'a Token, CsvError> {
        // get the last read char (required for empty line detection)
        let mut last_char = self.reader.get_last_char();

        // read the next char and set eol
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // empty line detection: eol AND (last char was EOL or beginning)
        if self.ignore_empty_lines {
            while eol && is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                if is_end_of_file(c) {
                    token.token_type = TokenType::Eof;
                    return Ok(token);
                }
            }
        }

        // did we reach eof during the last iteration already?
        if is_end_of_file(last_char) || (!self.is_delimiter(last_char) && is_end_of_file(c)) {
            token.token_type = TokenType::Eof;
            return Ok(token);
        }

        if is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line()?;
            if line.is_none() {
                token.token_type = TokenType::Eof;
                return Ok(token);
            }
            let comment = line.unwrap();
            let comment = comment.trim().to_string();
            token.content.push_str(&comment);
            token.token_type = TokenType::Comment;
            return Ok(token);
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

            if self.is_delimiter(c) {
                token.token_type = TokenType::Token;
            } else if eol {
                token.token_type = TokenType::EoRecord;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token)?;
            } else if is_end_of_file(c) {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
            }
        }
        Ok(token)
    }

    /// Return the first end-of-line sequence encountered.
    pub fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    fn parse_simple_token(&mut self, token: &mut Token, mut ch: i32) -> Result<(), CsvError> {
        loop {
            if self.read_end_of_line(ch)? {
                token.token_type = TokenType::EoRecord;
                break;
            } else if is_end_of_file(ch) {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
                break;
            } else if self.is_delimiter(ch) {
                token.token_type = TokenType::Token;
                break;
            } else if self.is_escape(ch) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    // unexpected char after escape — append escape + last char
                    token.content.push(ch as u8 as char);
                    token.content.push(self.reader.get_last_char() as u8 as char);
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap_or('\u{FFFD}'));
                }
                ch = self.reader.read()?;
            } else {
                token.content.push(char::from_u32(ch as u32).unwrap_or('\u{FFFD}'));
                ch = self.reader.read()?;
            }
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }

        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let start_line_number = self.reader.get_current_line_number();
        loop {
            let c = self.reader.read()?;

            if self.is_escape(c) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    token.content.push(c as u8 as char);
                    token.content.push(self.reader.get_last_char() as u8 as char);
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap_or('\u{FFFD}'));
                }
            } else if self.is_quote_char(c) {
                let ahead = self.reader.peek()?;
                if self.is_quote_char(ahead) {
                    // doubled quote -> single quote in content
                    let c2 = self.reader.read()?;
                    token.content.push(char::from_u32(c2 as u32).unwrap_or('\u{FFFD}'));
                } else {
                    // closing quote reached: consume whitespace until delimiter/EOL/EOF
                    loop {
                        let c2 = self.reader.read()?;
                        if self.is_delimiter(c2) {
                            token.token_type = TokenType::Token;
                            return Ok(());
                        } else if is_end_of_file(c2) {
                            token.token_type = TokenType::Eof;
                            token.is_ready = true;
                            return Ok(());
                        } else if self.read_end_of_line(c2)? {
                            token.token_type = TokenType::EoRecord;
                            return Ok(());
                        } else if !self.is_whitespace(c2) {
                            return Err(CsvError::Io(std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                format!(
                                    "(line {}) invalid char between encapsulated token and delimiter",
                                    self.reader.get_current_line_number()
                                ),
                            )));
                        }
                    }
                }
            } else if is_end_of_file(c) {
                return Err(CsvError::Io(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    format!(
                        "(startline {}) EOF reached before encapsulated token finished",
                        start_line_number
                    ),
                )));
            } else {
                token.content.push(char::from_u32(c as u32).unwrap_or('\u{FFFD}'));
            }
        }
    }

    fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read()?;
        match ch {
            _ if ch == 'r' as i32 => Ok(CR as i32),
            _ if ch == 'n' as i32 => Ok(LF as i32),
            _ if ch == 't' as i32 => Ok(TAB as i32),
            _ if ch == 'b' as i32 => Ok(BACKSPACE as i32),
            _ if ch == 'f' as i32 => Ok(FF as i32),
            _ if ch == CR as i32 || ch == LF as i32 || ch == FF as i32
                || ch == TAB as i32 || ch == BACKSPACE as i32 => Ok(ch),
            END_OF_STREAM => Err(CsvError::Io(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "EOF whilst processing escape sequence",
            ))),
            _ => {
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    Ok(END_OF_STREAM)
                }
            }
        }
    }

    /// Greedily accepts \n, \r and \r\n.
    fn read_end_of_line(&mut self, mut ch: i32) -> Result<bool, CsvError> {
        if ch == CR as i32 && self.reader.peek()? == LF as i32 {
            ch = self.reader.read()?;
            if self.first_eol.is_none() {
                self.first_eol = Some(crate::constants::CRLF.to_string());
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

    /// Java Character.isWhitespace equivalent.
    /// Java includes: tab(9), newline(10), VT(11), FF(12), CR(13),
    /// FS(28), GS(29), RS(30), US(31), space(32).
    /// Does NOT include non-breaking space (160) unlike Rust is_whitespace.
    fn is_whitespace(&self, c: i32) -> bool {
        if self.is_delimiter(c) {
            return false;
        }
        java_is_whitespace(c)
    }

    fn is_delimiter(&self, c: i32) -> bool {
        c == self.delimiter
    }

    fn is_quote_char(&self, c: i32) -> bool {
        c == self.quote_char
    }

    fn is_comment_start(&self, c: i32) -> bool {
        c == self.comment_start
    }

    fn is_escape(&self, c: i32) -> bool {
        c == self.escape
    }

    fn is_meta_char(&self, c: i32) -> bool {
        c == self.delimiter
            || c == self.escape
            || c == self.quote_char
            || c == self.comment_start
    }

    fn is_end_of_line(&self, c: i32) -> bool {
        c == LF as i32 || c == CR as i32
    }

    /// Return the current position in the source.
    pub fn get_character_position(&self) -> u64 {
        self.reader.get_position()
    }

    pub fn get_current_line_number(&self) -> u64 {
        self.reader.get_current_line_number()
    }
}

/// Replicates Java Character.isWhitespace(char):
/// U+0009 TAB, U+000A LF, U+000B VT, U+000C FF, U+000D CR,
/// U+001C FS, U+001D GS, U+001E RS, U+001F US, U+0020 SPACE.
fn java_is_whitespace(c: i32) -> bool {
    matches!(
        c,
        0x0009 | 0x000A | 0x000B | 0x000C | 0x000D
            | 0x001C | 0x001D | 0x001E | 0x001F | 0x0020
    )
}

fn is_start_of_line(ch: i32) -> bool {
    ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
}

fn is_end_of_file(ch: i32) -> bool {
    ch == END_OF_STREAM
}

fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end_matches(|c: char| java_is_whitespace(c as i32)).len();
    s.truncate(trimmed_len);
}
