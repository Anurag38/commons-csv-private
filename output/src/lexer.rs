use std::io::Read;
use crate::constants::{
    BACKSPACE, CR, END_OF_STREAM, FF, LF, TAB, UNDEFINED, DISABLED, is_java_whitespace,
};
use crate::error::CsvError;
use crate::format::CSVFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};

/// Tokenizes CSV input, mirroring Java's `Lexer`.
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    /// Cached delimiter as i32.
    delimiter: i32,
    /// Cached escape char as i32 (DISABLED if None).
    escape: i32,
    /// Cached quote char as i32 (DISABLED if None).
    quote_char: i32,
    /// Cached comment marker as i32 (DISABLED if None).
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    /// First EOL sequence encountered (for output).
    first_eol: Option<String>,
}

impl<R: Read> Lexer<R> {
    /// Creates a new `Lexer` with the given format and reader.
    pub fn new(format: CSVFormat, reader: ExtendedBufferedReader<R>) -> Self {
        let escape = map_null_to_disabled(format.escape_character());
        let quote_char = map_null_to_disabled(format.quote_character());
        let comment_start = map_null_to_disabled(format.comment_marker());
        let delimiter = format.delimiter() as i32;
        let ignore_surrounding_spaces = format.ignore_surrounding_spaces();
        let ignore_empty_lines = format.ignore_empty_lines();
        Lexer {
            reader,
            delimiter,
            escape,
            quote_char,
            comment_start,
            ignore_surrounding_spaces,
            ignore_empty_lines,
            first_eol: None,
        }
    }

    /// Returns the first EOL sequence seen.
    pub fn first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Reads the next token into `token`, returning a reference to it.
    pub fn next_token<'a>(&mut self, token: &'a mut Token) -> Result<&'a Token, CsvError> {
        // get the last read char (required for empty line detection)
        let mut last_char = self.reader.last_char();

        // read the next char and set eol
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // empty line detection
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = TokenType::Eof;
                    return Ok(token);
                }
            }
        }

        // EOF checks
        if self.is_end_of_file(last_char)
            || (!self.is_delimiter(last_char) && self.is_end_of_file(c))
        {
            token.token_type = TokenType::Eof;
            return Ok(token);
        }

        // comment detection
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            match self.reader.read_line()? {
                None => {
                    token.token_type = TokenType::Eof;
                    return Ok(token);
                }
                Some(line) => {
                    // Java String.trim() removes chars with codepoint <= U+0020 (not Unicode whitespace)
                    let comment = line.trim_matches(|c: char| c as u32 <= 0x0020).to_string();
                    token.content.push_str(&comment);
                    token.token_type = TokenType::Comment;
                    return Ok(token);
                }
            }
        }

        // main tokenization loop
        while token.token_type == TokenType::Invalid {
            // ignore whitespace at beginning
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
            } else if self.is_end_of_file(c) {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
            }
        }
        Ok(token)
    }

    fn parse_simple_token(&mut self, token: &mut Token, mut ch: i32) -> Result<(), CsvError> {
        loop {
            if self.read_end_of_line(ch)? {
                token.token_type = TokenType::EoRecord;
                break;
            } else if self.is_end_of_file(ch) {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
                break;
            } else if self.is_delimiter(ch) {
                token.token_type = TokenType::Token;
                break;
            } else if self.is_escape(ch) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    // unexpected char after escape — append escape char + last char
                    token.content.push(char::from_u32(ch as u32).unwrap());
                    let lc = self.reader.last_char();
                    if lc >= 0 {
                        token.content.push(char::from_u32(lc as u32).unwrap());
                    }
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap());
                }
                ch = self.reader.read()?;
            } else {
                token.content.push(char::from_u32(ch as u32).unwrap());
                ch = self.reader.read()?;
            }
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }
        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let start_line = self.current_line_number();
        loop {
            let c = self.reader.read()?;
            if self.is_escape(c) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    token.content.push(char::from_u32(c as u32).unwrap());
                    let lc = self.reader.last_char();
                    if lc >= 0 {
                        token.content.push(char::from_u32(lc as u32).unwrap());
                    }
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap());
                }
            } else if self.is_quote_char(c) {
                let next = self.reader.look_ahead()?;
                if self.is_quote_char(next) {
                    // doubled quote
                    let c2 = self.reader.read()?;
                    token.content.push(char::from_u32(c2 as u32).unwrap());
                } else {
                    // end of encapsulated token: skip whitespace until delimiter/EOL/EOF
                    loop {
                        let c2 = self.reader.read()?;
                        if self.is_delimiter(c2) {
                            token.token_type = TokenType::Token;
                            return Ok(());
                        } else if self.is_end_of_file(c2) {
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
                                    self.current_line_number()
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
                        start_line
                    ),
                )));
            } else {
                token.content.push(char::from_u32(c as u32).unwrap());
            }
        }
    }

    /// Handles escape sequence. The escape char has just been read.
    /// Returns the unescaped char as i32, or END_OF_STREAM if the following char is invalid.
    fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read()?;
        match ch {
            x if x == b'r' as i32 => Ok(CR as i32),
            x if x == b'n' as i32 => Ok(LF as i32),
            x if x == b't' as i32 => Ok(TAB as i32),
            x if x == b'b' as i32 => Ok(BACKSPACE as i32),
            x if x == b'f' as i32 => Ok(FF as i32),
            x if x == CR as i32 => Ok(ch),
            x if x == LF as i32 => Ok(ch),
            x if x == FF as i32 => Ok(ch),
            x if x == TAB as i32 => Ok(ch),
            x if x == BACKSPACE as i32 => Ok(ch),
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

    /// Greedily accepts \n, \r, \r\n. Returns true if ch is a line terminator.
    /// Captures firstEol.
    fn read_end_of_line(&mut self, mut ch: i32) -> Result<bool, CsvError> {
        if ch == CR as i32 && self.reader.look_ahead()? == LF as i32 {
            ch = self.reader.read()?;
            if self.first_eol.is_none() {
                self.first_eol = Some("\r\n".to_string());
            }
        }
        if self.first_eol.is_none() {
            if ch == LF as i32 {
                self.first_eol = Some("\n".to_string());
            } else if ch == CR as i32 {
                self.first_eol = Some("\r".to_string());
            }
        }
        Ok(ch == LF as i32 || ch == CR as i32)
    }

    /// Returns the current line number from the underlying reader.
    pub fn current_line_number(&self) -> u64 {
        self.reader.current_line_number()
    }

    /// Returns the current character position in the stream.
    pub fn character_position(&self) -> u64 {
        self.reader.get_position()
    }

    /// Closes the underlying reader.
    pub fn close(&mut self) -> Result<(), CsvError> {
        self.reader.close()
    }

    /// Returns whether the underlying reader is closed.
    pub fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    // --- predicate helpers ---

    fn is_whitespace(&self, ch: i32) -> bool {
        !self.is_delimiter(ch) && is_java_whitespace(ch)
    }

    fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    fn is_end_of_file(&self, ch: i32) -> bool {
        ch == END_OF_STREAM
    }

    fn is_delimiter(&self, ch: i32) -> bool {
        ch == self.delimiter
    }

    fn is_escape(&self, ch: i32) -> bool {
        self.escape != DISABLED && ch == self.escape
    }

    fn is_quote_char(&self, ch: i32) -> bool {
        self.quote_char != DISABLED && ch == self.quote_char
    }

    fn is_comment_start(&self, ch: i32) -> bool {
        self.comment_start != DISABLED && ch == self.comment_start
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.delimiter
            || (self.escape != DISABLED && ch == self.escape)
            || (self.quote_char != DISABLED && ch == self.quote_char)
            || (self.comment_start != DISABLED && ch == self.comment_start)
    }
}

/// Trims trailing Java-whitespace from a String buffer.
fn trim_trailing_spaces(buf: &mut String) {
    let mut len = buf.len();
    // We need to trim by chars, not bytes
    loop {
        if len == 0 {
            break;
        }
        let ch = buf[..len].chars().next_back().unwrap();
        if is_java_whitespace(ch as i32) {
            len -= ch.len_utf8();
        } else {
            break;
        }
    }
    buf.truncate(len);
}

/// Maps an `Option<char>` to DISABLED or the char as i32.
fn map_null_to_disabled(c: Option<char>) -> i32 {
    match c {
        None => DISABLED,
        Some(ch) => ch as i32,
    }
}
