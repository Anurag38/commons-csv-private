// Port of Lexer.java

use std::io;

use crate::constants::{BACKSPACE, CR, CRLF, FF, LF, TAB, UNDEFINED};
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::reader::{ExtendedBufferedReader, EOF};
use crate::token::{Token, TokenType};

/// Lexical analyzer for CSV streams.
/// Port of org.apache.commons.csv.Lexer.
pub struct Lexer {
    delimiter: Vec<char>,
    delimiter_buf: Vec<char>,
    #[allow(dead_code)]
    escape_delimiter_buf: Vec<char>,
    escape: i32,
    quote_char: i32,
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
    reader: ExtendedBufferedReader,
    first_eol: Option<String>,
    is_last_token_delimiter: bool,
}

impl Lexer {
    pub fn new(format: &CsvFormat, reader: ExtendedBufferedReader) -> Self {
        let delimiter: Vec<char> = format.get_delimiter_char_array();
        let dlen = delimiter.len();
        let escape = null_to_disabled(format.get_escape_character());
        let quote_char = null_to_disabled(format.get_quote_character());
        let comment_start = null_to_disabled(format.get_comment_marker());
        Lexer {
            delimiter_buf: vec!['\0'; if dlen > 1 { dlen - 1 } else { 0 }],
            escape_delimiter_buf: vec!['\0'; if dlen > 0 { 2 * dlen - 1 } else { 0 }],
            delimiter,
            escape,
            quote_char,
            comment_start,
            ignore_surrounding_spaces: format.get_ignore_surrounding_spaces(),
            ignore_empty_lines: format.get_ignore_empty_lines(),
            lenient_eof: format.get_lenient_eof(),
            trailing_data: format.get_trailing_data(),
            reader,
            first_eol: None,
            is_last_token_delimiter: false,
        }
    }

    pub fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    pub fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    pub fn get_character_position(&self) -> i64 {
        self.reader.get_position()
    }

    pub fn get_current_line_number(&self) -> i64 {
        self.reader.get_line_number()
    }

    pub fn get_bytes_read(&self) -> i64 {
        self.reader.get_bytes_read()
    }

    pub fn close(&mut self) {
        self.reader.close();
    }

    /// Returns the next token. The token is reset before calling.
    pub fn next_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let mut last_char = self.reader.get_last_char();
        let mut c = self.reader.read().map_err(io_to_csv)?;
        let mut eol = self.read_end_of_line(c).map_err(io_to_csv)?;

        if self.ignore_empty_lines {
            while eol && is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read().map_err(io_to_csv)?;
                eol = self.read_end_of_line(c).map_err(io_to_csv)?;
                if c == EOF {
                    token.token_type = TokenType::Eof;
                    return Ok(());
                }
            }
        }

        if last_char == EOF || (!self.is_last_token_delimiter && c == EOF) {
            token.token_type = TokenType::Eof;
            return Ok(());
        }

        if is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line().map_err(io_to_csv)?;
            match line {
                None => {
                    token.token_type = TokenType::Eof;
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

        while token.token_type == TokenType::Invalid {
            let mut delimiter_matched = false;

            if self.ignore_surrounding_spaces {
                while java_is_whitespace(c) && !eol {
                    if self.is_delimiter(c).map_err(io_to_csv)? {
                        delimiter_matched = true;
                        break;
                    }
                    c = self.reader.read().map_err(io_to_csv)?;
                    eol = self.read_end_of_line(c).map_err(io_to_csv)?;
                }
            }

            if delimiter_matched || self.is_delimiter(c).map_err(io_to_csv)? {
                token.token_type = TokenType::Token;
            } else if eol {
                token.token_type = TokenType::EoRecord;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token).map_err(io_to_csv)?;
            } else if c == EOF {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c).map_err(io_to_csv)?;
            }
        }
        Ok(())
    }

    fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    fn is_delimiter(&mut self, ch: i32) -> io::Result<bool> {
        self.is_last_token_delimiter = false;
        if self.delimiter.is_empty() || ch != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Multi-char delimiter
        let dlen = self.delimiter.len();
        for b in self.delimiter_buf.iter_mut() {
            *b = '\0';
        }
        self.reader.peek_buf(&mut self.delimiter_buf.clone())?;
        // Re-peek using a temp
        let mut tmp = vec!['\0'; dlen - 1];
        self.reader.peek_buf(&mut tmp)?;
        for (i, &tc) in tmp.iter().enumerate() {
            if tc != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        // Consume
        let mut consume = vec!['\0'; dlen - 1];
        let count = self.reader.read_buf(&mut consume, 0, dlen - 1)?;
        self.is_last_token_delimiter = count != EOF;
        Ok(self.is_last_token_delimiter)
    }

    fn is_end_of_file(&self, ch: i32) -> bool {
        ch == EOF
    }

    fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    fn is_escape_delimiter(&mut self) -> io::Result<bool> {
        let dlen = self.delimiter.len();
        let buf_len = 2 * dlen - 1;
        let mut tmp = vec!['\0'; buf_len];
        self.reader.peek_buf(&mut tmp)?;
        if tmp.is_empty() || tmp[0] != self.delimiter[0] {
            return Ok(false);
        }
        for i in 1..dlen {
            if tmp[2 * i] != self.delimiter[i] || tmp[2 * i - 1] != char::from_u32(self.escape as u32).unwrap_or('\0') {
                return Ok(false);
            }
        }
        let mut consume = vec!['\0'; buf_len];
        let count = self.reader.read_buf(&mut consume, 0, buf_len)?;
        Ok(count != EOF)
    }

    fn append_next_escaped_character_to_token(&mut self, token: &mut Token) -> io::Result<()> {
        if self.is_escape_delimiter()? {
            let delim: String = self.delimiter.iter().collect();
            token.content.push_str(&delim);
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                let esc_ch = char::from_u32(self.escape as u32).unwrap_or('\0');
                let last = self.reader.get_last_char();
                let last_ch = char::from_u32(last as u32).unwrap_or('\0');
                token.content.push(esc_ch);
                token.content.push(last_ch);
            } else {
                token.content.push(char::from_u32(unescaped as u32).unwrap_or('\0'));
            }
        }
        Ok(())
    }

    fn read_escape(&mut self) -> io::Result<i32> {
        let ch = self.reader.read()?;
        match char::from_u32(ch as u32) {
            Some('r') => Ok(CR as i32),
            Some('n') => Ok(LF as i32),
            Some('t') => Ok(TAB as i32),
            Some('b') => Ok(BACKSPACE as i32),
            Some('f') => Ok(FF as i32),
            _ if ch == CR as i32 || ch == LF as i32 || ch == FF as i32 || ch == TAB as i32 || ch == BACKSPACE as i32 => {
                Ok(ch)
            }
            _ if ch == EOF => {
                Err(io::Error::new(io::ErrorKind::InvalidData, "EOF while processing escape sequence"))
            }
            _ => {
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    Ok(EOF) // unknown escape: caller will use last_char
                }
            }
        }
    }

    fn parse_simple_token(&mut self, token: &mut Token, ch: i32) -> io::Result<()> {
        let mut cur = ch;
        loop {
            if self.read_end_of_line(cur)? {
                token.token_type = TokenType::EoRecord;
                break;
            }
            if self.is_end_of_file(cur) {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
                break;
            }
            if self.is_delimiter(cur)? {
                token.token_type = TokenType::Token;
                break;
            }
            if self.is_escape(cur) {
                self.append_next_escaped_character_to_token(token)?;
            } else {
                token.content.push(char::from_u32(cur as u32).unwrap_or('\0'));
            }
            cur = self.reader.read()?;
        }
        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }
        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> io::Result<()> {
        token.is_quoted = true;
        let start_line_number = self.get_current_line_number();
        loop {
            let c = self.reader.read()?;
            if self.is_quote_char(c) {
                let next_peek = self.reader.peek()?;
                if self.is_quote_char(next_peek) {
                    // doubled quote
                    let c2 = self.reader.read()?;
                    token.content.push(char::from_u32(c2 as u32).unwrap_or('\0'));
                } else {
                    // end of encapsulated token: skip whitespace to delimiter
                    loop {
                        let c2 = self.reader.read()?;
                        if self.is_delimiter(c2)? {
                            token.token_type = TokenType::Token;
                            return Ok(());
                        }
                        if self.is_end_of_file(c2) {
                            token.token_type = TokenType::Eof;
                            token.is_ready = true;
                            return Ok(());
                        }
                        if self.read_end_of_line(c2)? {
                            token.token_type = TokenType::EoRecord;
                            return Ok(());
                        }
                        if self.trailing_data {
                            token.content.push(char::from_u32(c2 as u32).unwrap_or('\0'));
                        } else if !java_is_whitespace(c2) {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                format!(
                                    "Invalid character between encapsulated token and delimiter at line: {}, position: {}",
                                    self.get_current_line_number(),
                                    self.get_character_position()
                                ),
                            ));
                        }
                    }
                }
            } else if self.is_escape(c) {
                self.append_next_escaped_character_to_token(token)?;
            } else if self.is_end_of_file(c) {
                if self.lenient_eof {
                    token.token_type = TokenType::Eof;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("(startline {}) EOF reached before encapsulated token finished", start_line_number),
                ));
            } else {
                token.content.push(char::from_u32(c as u32).unwrap_or('\0'));
            }
        }
    }

    fn read_end_of_line(&mut self, ch: i32) -> io::Result<bool> {
        let mut cur = ch;
        if cur == CR as i32 && self.reader.peek()? == LF as i32 {
            cur = self.reader.read()?;
            if self.first_eol.is_none() {
                self.first_eol = Some(CRLF.to_string());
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
}

fn null_to_disabled(c: Option<char>) -> i32 {
    match c {
        None => UNDEFINED,
        Some(ch) => ch as i32,
    }
}

fn is_start_of_line(ch: i32) -> bool {
    ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
}

/// Java Character.isWhitespace — strips ASCII control chars and Unicode spaces.
/// Java: \t \n \x0B \x0C \r \x1C \x1D \x1E \x1F \x20
/// NOT: \xA0,  ,   (non-breaking spaces)
pub fn java_is_whitespace(ch: i32) -> bool {
    if ch < 0 {
        return false;
    }
    let c = ch as u32;
    matches!(c, 0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0x1C | 0x1D | 0x1E | 0x1F | 0x20)
}

fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end_matches(|c: char| java_is_whitespace(c as i32)).len();
    s.truncate(trimmed_len);
}

fn io_to_csv(e: io::Error) -> CsvError {
    CsvError::Csv(e.to_string())
}
