// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! CSV lexer — tokenizes a character stream according to a `CSVFormat`.
//!
//! Ported from `org.apache.commons.csv.Lexer`.

use std::io::{self, Read};
use crate::constants::{BACKSPACE, CR, END_OF_STREAM, FF, LF, TAB, UNDEFINED};
use crate::format::CSVFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};
use crate::Result;

/// Sentinel value used for disabled options (quote, escape, comment).
/// Value ￾ won't collide with EOF (-1) or UNDEFINED (-2) or any valid char.
const DISABLED: i32 = 0xFFFE;

/// Lexer that reads tokens from an `ExtendedBufferedReader` according to a `CSVFormat`.
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    format: CSVFormat,
    delimiter: i32,
    escape: i32,
    quote_char: i32,
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    first_eol: Option<String>,
    /// Whether the first token on the current line has been emitted.
    first_token: bool,
}

impl<R: Read> Lexer<R> {
    /// Creates a new `Lexer` reading from `reader` with `format`.
    pub fn new(format: CSVFormat, reader: ExtendedBufferedReader<R>) -> Self {
        let delimiter = format.get_delimiter() as i32;
        let escape = map_null_to_disabled(format.get_escape_character());
        let quote_char = map_null_to_disabled(format.get_quote_character());
        let comment_start = map_null_to_disabled(format.get_comment_marker());
        let ignore_surrounding_spaces = format.get_ignore_surrounding_spaces();
        let ignore_empty_lines = format.get_ignore_empty_lines();
        Lexer {
            reader,
            format,
            delimiter,
            escape,
            quote_char,
            comment_start,
            ignore_surrounding_spaces,
            ignore_empty_lines,
            first_eol: None,
            first_token: true,
        }
    }

    /// Returns the current character position in the underlying reader.
    pub fn char_position(&self) -> i64 {
        self.reader.position()
    }

    /// Returns the current line number in the underlying reader.
    pub fn current_line_number(&self) -> i64 {
        self.reader.current_line_number()
    }

    /// Returns the first end-of-line sequence encountered, or `None`.
    pub fn first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Returns whether the underlying reader is closed.
    pub fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    /// Reads the next token into `token`, resetting it first.
    pub fn next_token(&mut self, token: &mut Token) -> Result<()> {
        token.reset();

        // get the last read char (required for empty line detection)
        let mut last_char = self.reader.last_char();

        // read the next char and set eol
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // empty line detection: eol AND (last char was EOL or beginning)
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = TokenType::Eof;
                    return Ok(());
                }
            }
        }

        // did we reach eof during the last iteration already?
        if self.is_end_of_file(last_char) || (!self.is_delimiter(last_char) && self.is_end_of_file(c)) {
            token.token_type = TokenType::Eof;
            return Ok(());
        }

        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line()?;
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

        // main loop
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
            } else if self.is_end_of_file(c) {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
            }
        }

        Ok(())
    }

    fn parse_simple_token(&mut self, token: &mut Token, mut ch: i32) -> io::Result<()> {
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
                    token.content.push(char::from_u32(ch as u32).unwrap_or('\0'));
                    token.content.push(char::from_u32(self.reader.last_char() as u32).unwrap_or('\0'));
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap_or('\0'));
                }
                ch = self.reader.read()?;
            } else {
                token.content.push(char::from_u32(ch as u32).unwrap_or('\0'));
                ch = self.reader.read()?;
            }
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }

        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> io::Result<()> {
        let start_line_number = self.current_line_number();
        loop {
            let c = self.reader.read()?;

            if self.is_escape(c) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    token.content.push(char::from_u32(c as u32).unwrap_or('\0'));
                    token.content.push(char::from_u32(self.reader.last_char() as u32).unwrap_or('\0'));
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap_or('\0'));
                }
            } else if self.is_quote_char(c) {
                let peek = self.reader.peek()?;
                if self.is_quote_char(peek) {
                    // quote doubling
                    let c2 = self.reader.read()?;
                    token.content.push(char::from_u32(c2 as u32).unwrap_or('\0'));
                } else {
                    // end of encapsulated token - consume whitespace until delimiter/EOL/EOF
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
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                format!(
                                    "(line {}) invalid char between encapsulated token and delimiter",
                                    self.current_line_number()
                                ),
                            ));
                        }
                    }
                }
            } else if self.is_end_of_file(c) {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    format!(
                        "(startline {}) EOF reached before encapsulated token finished",
                        start_line_number
                    ),
                ));
            } else {
                token.content.push(char::from_u32(c as u32).unwrap_or('\0'));
            }
        }
    }

    fn read_escape(&mut self) -> io::Result<i32> {
        let ch = self.reader.read()?;
        match ch {
            r if r == 'r' as i32 => Ok(CR as i32),
            r if r == 'n' as i32 => Ok(LF as i32),
            r if r == 't' as i32 => Ok(TAB as i32),
            r if r == 'b' as i32 => Ok(BACKSPACE as i32),
            r if r == 'f' as i32 => Ok(FF as i32),
            r if r == CR as i32 => Ok(CR as i32),
            r if r == LF as i32 => Ok(LF as i32),
            r if r == FF as i32 => Ok(FF as i32),
            r if r == TAB as i32 => Ok(TAB as i32),
            r if r == BACKSPACE as i32 => Ok(BACKSPACE as i32),
            END_OF_STREAM => Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "EOF whilst processing escape sequence",
            )),
            other => {
                if self.is_meta_char(other) {
                    Ok(other)
                } else {
                    Ok(END_OF_STREAM)
                }
            }
        }
    }

    fn read_end_of_line(&mut self, ch: i32) -> io::Result<bool> {
        if ch == CR as i32 && self.reader.peek()? == LF as i32 {
            self.reader.read()?;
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

    fn is_whitespace(&self, ch: i32) -> bool {
        if self.is_delimiter(ch) { return false; }
        if ch < 0 { return false; }
        char::from_u32(ch as u32).map(|c| c.is_whitespace()).unwrap_or(false)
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
        ch == self.escape
    }

    fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.delimiter || ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    /// Closes the underlying reader.
    pub fn close(&mut self) -> io::Result<()> {
        self.reader.close()
    }
}

fn map_null_to_disabled(c: Option<char>) -> i32 {
    c.map(|ch| ch as i32).unwrap_or(DISABLED)
}

fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end_matches(|c: char| c.is_whitespace()).len();
    s.truncate(trimmed_len);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CSVFormat;
    use crate::reader::ExtendedBufferedReader;
    use crate::token::TokenType;

    fn make_lexer(s: &'static str) -> Lexer<&'static [u8]> {
        let fmt = CSVFormat::default();
        let reader = ExtendedBufferedReader::new(s.as_bytes());
        Lexer::new(fmt, reader)
    }

    fn next(lexer: &mut Lexer<&'static [u8]>) -> Token {
        let mut t = Token::new();
        lexer.next_token(&mut t).unwrap();
        t
    }

    #[test]
    fn test_simple_token() {
        let mut lex = make_lexer("a,b,c");
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Token);
        assert_eq!(t.content, "a");
        let t = next(&mut lex);
        assert_eq!(t.content, "b");
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "c");
    }

    #[test]
    fn test_quoted_token() {
        let mut lex = make_lexer("\"hello\",world");
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Token);
        assert_eq!(t.content, "hello");
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "world");
    }

    #[test]
    fn test_quote_doubling() {
        let mut lex = make_lexer("\"he\"\"llo\"");
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "he\"llo");
    }

    #[test]
    fn test_eol_token() {
        let mut lex = make_lexer("a\nb");
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::EoRecord);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "b");
    }

    #[test]
    fn test_empty_input() {
        let mut lex = make_lexer("");
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
    }

    #[test]
    fn test_first_eol_lf() {
        let mut lex = make_lexer("a\nb");
        next(&mut lex);
        next(&mut lex);
        assert_eq!(lex.first_eol(), Some("\n"));
    }

    #[test]
    fn test_first_eol_crlf() {
        let mut lex = make_lexer("a\r\nb");
        next(&mut lex);
        next(&mut lex);
        assert_eq!(lex.first_eol(), Some("\r\n"));
    }

    #[test]
    fn test_comment() {
        let fmt = CSVFormat::default().with_comment_marker('#');
        let reader = ExtendedBufferedReader::new("# comment\nval".as_bytes());
        let mut lex = Lexer::new(fmt, reader);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Comment);
        assert_eq!(t.content, "comment");
    }

    #[test]
    fn test_ignore_empty_lines() {
        let fmt = CSVFormat::default().with_ignore_empty_lines(true);
        let reader = ExtendedBufferedReader::new("\n\nval".as_bytes());
        let mut lex = Lexer::new(fmt, reader);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "val");
    }

    #[test]
    fn test_eof_in_quoted_token() {
        let fmt = CSVFormat::default();
        let reader = ExtendedBufferedReader::new("\"hello".as_bytes());
        let mut lex = Lexer::new(fmt, reader);
        let mut t = Token::new();
        let result = lex.next_token(&mut t);
        assert!(result.is_err());
        let err = result.unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("EOF reached before encapsulated token finished"), "got: {}", msg);
    }
}
