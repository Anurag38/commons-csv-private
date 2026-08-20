use std::io;

use crate::constants::{CR, LF, UNDEFINED};
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::reader::{ExtendedBufferedReader, EOF};
use crate::token::{Token, TokenType};

/// Lexical analyzer for CSV input.
///
/// Generic over `R: Read` so that `parser.rs`'s `Lexer<R>` reference compiles
/// without modification. Internally wraps the reader in an
/// `ExtendedBufferedReader`.
pub struct Lexer<R: io::Read> {
    pub(crate) reader: ExtendedBufferedReader<R>,
    delimiter: Vec<char>,
    delimiter_buf: Vec<char>,
    escape_delimiter_buf: Vec<char>,
    escape: i32,
    quote_char: i32,
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
    is_last_token_delimiter: bool,
    first_eol: Option<String>,
}

impl<R: io::Read> Lexer<R> {
    /// Creates a new `Lexer` from a format and reader.
    pub fn new(format: &CsvFormat, reader: R) -> Self {
        let delimiter: Vec<char> = format.delimiter.chars().collect();
        let dlen = delimiter.len();
        Lexer {
            reader: ExtendedBufferedReader::new(reader),
            delimiter_buf: vec!['\0'; if dlen > 0 { dlen - 1 } else { 0 }],
            escape_delimiter_buf: vec!['\0'; if dlen > 0 { 2 * dlen - 1 } else { 0 }],
            delimiter,
            escape: null_to_disabled(format.escape_character),
            quote_char: null_to_disabled(format.quote_character),
            comment_start: null_to_disabled(format.comment_marker),
            ignore_surrounding_spaces: format.ignore_surrounding_spaces,
            ignore_empty_lines: format.ignore_empty_lines,
            lenient_eof: format.lenient_eof,
            trailing_data: format.trailing_data,
            is_last_token_delimiter: false,
            first_eol: None,
        }
    }

    // ---- public accessors ----

    pub fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    pub fn get_current_line_number(&self) -> i64 {
        self.reader.get_line_number()
    }

    pub fn get_character_position(&self) -> i64 {
        self.reader.get_position()
    }

    pub fn get_bytes_read(&self) -> i64 {
        self.reader.get_bytes_read()
    }

    pub fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    pub fn close(&mut self) {
        self.reader.close();
    }

    // ---- main token entry point ----

    /// Reads the next token from the input stream into `token`.
    pub fn next_token<'t>(&mut self, token: &'t mut Token) -> Result<&'t Token, CsvError> {
        // Reset token state
        token.reset();
        token.content.reserve(64); // pre-size hot loop buffer

        // Get the last read char (required for empty line detection)
        let mut last_char = self.reader.get_last_char();
        // Read the next char
        let mut c = self.reader.read()?;
        // Note: readEndOfLine swallows LF if c == CR
        let mut eol = self.read_end_of_line(c)?;

        // Empty line detection: eol AND last char was EOL or beginning
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.type_ = TokenType::Eof;
                    return Ok(token);
                }
            }
        }

        // Did we reach EOF during the last iteration already?
        if self.is_end_of_file(last_char) || (!self.is_last_token_delimiter && self.is_end_of_file(c)) {
            token.type_ = TokenType::Eof;
            return Ok(token);
        }

        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line()?;
            if let Some(line) = line {
                let comment = line.trim().to_string();
                token.content.push_str(&comment);
                token.type_ = TokenType::Comment;
            } else {
                token.type_ = TokenType::Eof;
            }
            return Ok(token);
        }

        // Main token parsing loop
        while token.type_ == TokenType::Invalid {
            let mut delimiter_matched = false;

            // Ignore whitespace at beginning of token
            if self.ignore_surrounding_spaces {
                while (c as u8 as char).is_ascii_whitespace() && !eol {
                    if self.is_delimiter(c)? {
                        delimiter_matched = true;
                        break;
                    }
                    c = self.reader.read()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if delimiter_matched || self.is_delimiter(c)? {
                token.type_ = TokenType::Token;
            } else if eol {
                token.type_ = TokenType::EoRecord;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token)?;
            } else if self.is_end_of_file(c) {
                token.type_ = TokenType::Eof;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
            }
        }

        Ok(token)
    }

    // ---- private helpers ----

    fn is_end_of_file(&self, ch: i32) -> bool {
        ch == EOF
    }

    fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    /// Tests whether the next chars constitute a delimiter.
    /// For multi-char delimiters, peeks ahead and consumes on match.
    fn is_delimiter(&mut self, ch: i32) -> Result<bool, CsvError> {
        self.is_last_token_delimiter = false;
        if self.delimiter.is_empty() {
            return Ok(false);
        }
        if ch != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Multi-char delimiter: peek ahead delimiter.len()-1 chars
        self.reader.peek_buf(&mut self.delimiter_buf)?;
        for i in 0..self.delimiter_buf.len() {
            if self.delimiter_buf[i] != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        // Match: consume the rest of the delimiter
        let count = self.reader.read_buf(&mut self.delimiter_buf)?;
        self.is_last_token_delimiter = count != EOF;
        Ok(self.is_last_token_delimiter)
    }

    /// Tests if the next chars form an escape+delimiter sequence.
    fn is_escape_delimiter(&mut self) -> Result<bool, CsvError> {
        self.reader.peek_buf(&mut self.escape_delimiter_buf)?;
        if self.escape_delimiter_buf.is_empty() {
            return Ok(false);
        }
        if self.escape_delimiter_buf[0] != self.delimiter[0] {
            return Ok(false);
        }
        for i in 1..self.delimiter.len() {
            if self.escape_delimiter_buf[2 * i] != self.delimiter[i]
                || self.escape_delimiter_buf[2 * i - 1] as i32 != self.escape
            {
                return Ok(false);
            }
        }
        let count = self.reader.read_buf(&mut self.escape_delimiter_buf)?;
        Ok(count != EOF)
    }

    fn append_next_escaped_character_to_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        if self.is_escape_delimiter()? {
            // Append the full delimiter string
            let delim: String = self.delimiter.iter().collect();
            token.content.push_str(&delim);
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                let last = self.reader.get_last_char();
                token.content.push(self.escape as u8 as char);
                if last != EOF {
                    token.content.push(last as u8 as char);
                }
            } else {
                token.content.push(unescaped as u8 as char);
            }
        }
        Ok(())
    }

    /// Parses a simple (unquoted) token starting with `ch`.
    fn parse_simple_token(&mut self, token: &mut Token, ch: i32) -> Result<(), CsvError> {
        token.content.reserve(64); // pre-size hot loop buffer
        let mut cur = ch;
        loop {
            if self.read_end_of_line(cur)? {
                token.type_ = TokenType::EoRecord;
                break;
            }
            if self.is_end_of_file(cur) {
                token.type_ = TokenType::Eof;
                token.is_ready = true;
                break;
            }
            if self.is_delimiter(cur)? {
                token.type_ = TokenType::Token;
                break;
            }
            if self.is_escape(cur) {
                self.append_next_escaped_character_to_token(token)?;
            } else {
                token.content.push(cur as u8 as char);
            }
            cur = self.reader.read()?;
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }

        Ok(())
    }

    /// Parses an encapsulated (quoted) token.
    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        token.content.reserve(64); // pre-size hot loop buffer
        token.is_quoted = true;
        let start_line_number = self.get_current_line_number();
        loop {
            let c = self.reader.read()?;
            if self.is_quote_char(c) {
                let peeked = self.reader.peek()?;
                if self.is_quote_char(peeked) {
                    // Doubled quote -> single quote in content
                    let c2 = self.reader.read()?;
                    token.content.push(c2 as u8 as char);
                } else {
                    // End of encapsulated token: skip whitespace until delimiter/EOL/EOF
                    loop {
                        let c2 = self.reader.read()?;
                        if self.is_delimiter(c2)? {
                            token.type_ = TokenType::Token;
                            return Ok(());
                        }
                        if self.is_end_of_file(c2) {
                            token.type_ = TokenType::Eof;
                            token.is_ready = true;
                            return Ok(());
                        }
                        if self.read_end_of_line(c2)? {
                            token.type_ = TokenType::EoRecord;
                            return Ok(());
                        }
                        if self.trailing_data {
                            token.content.push(c2 as u8 as char);
                        } else if !(c2 as u8 as char).is_ascii_whitespace() {
                            return Err(CsvError::InvalidCharAfterQuote(format!(
                                "Invalid character between encapsulated token and delimiter at line: {}, position: {}",
                                self.get_current_line_number(),
                                self.get_character_position()
                            )));
                        }
                    }
                }
            } else if self.is_escape(c) {
                self.append_next_escaped_character_to_token(token)?;
            } else if self.is_end_of_file(c) {
                if self.lenient_eof {
                    token.type_ = TokenType::Eof;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(CsvError::EofInEncapsulatedToken(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line_number
                )));
            } else {
                token.content.push(c as u8 as char);
            }
        }
    }

    /// Greedily consumes CR+LF (or just CR or LF).
    /// Records the first EOL seen in `first_eol`.
    fn read_end_of_line(&mut self, ch: i32) -> Result<bool, CsvError> {
        let mut cur = ch;
        if cur == CR as i32 && self.reader.peek()? == LF as i32 {
            cur = self.reader.read()?;
            if self.first_eol.is_none() {
                self.first_eol = Some(crate::constants::CRLF.to_string());
            }
        }
        if self.first_eol.is_none() {
            if cur == LF as i32 {
                self.first_eol = Some(String::from('\n'));
            } else if cur == CR as i32 {
                self.first_eol = Some(String::from('\r'));
            }
        }
        Ok(cur == LF as i32 || cur == CR as i32)
    }

    fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read()?;
        match ch {
            x if x == b'r' as i32 => Ok(CR as i32),
            x if x == b'n' as i32 => Ok(LF as i32),
            x if x == b't' as i32 => Ok(crate::constants::TAB as i32),
            x if x == b'b' as i32 => Ok(crate::constants::BACKSPACE as i32),
            x if x == b'f' as i32 => Ok(crate::constants::FF as i32),
            x if x == CR as i32 => Ok(ch),
            x if x == LF as i32 => Ok(ch),
            x if x == crate::constants::FF as i32 => Ok(ch),
            x if x == crate::constants::TAB as i32 => Ok(ch),
            x if x == crate::constants::BACKSPACE as i32 => Ok(ch),
            EOF => Err(CsvError::EofInEscape(
                "EOF while processing escape sequence".to_string(),
            )),
            _ => {
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    Ok(EOF)
                }
            }
        }
    }
}

fn null_to_disabled(c: Option<char>) -> i32 {
    match c {
        Some(ch) => ch as i32,
        None => UNDEFINED,
    }
}

fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end().len();
    s.truncate(trimmed_len);
}
