use std::io::Read;
use crate::error::CsvError;
use crate::format::CSVFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};

/// Lexer for CSV input.
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    format: CSVFormat,
    first_eol: Option<String>,
}

impl<R: Read> Lexer<R> {
    pub fn new(reader: ExtendedBufferedReader<R>, format: CSVFormat) -> Self {
        Lexer { reader, format, first_eol: None }
    }

    /// Return the next token.
    pub fn next_token(&mut self, token: &mut Token) -> Result<&Token, CsvError> {
        unimplemented!()
    }

    /// Return the first end-of-line sequence encountered.
    pub fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    fn parse_simple_token(&mut self, token: &mut Token, c: i32) -> Result<(), CsvError> {
        unimplemented!()
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        unimplemented!()
    }

    fn read_escape(&mut self) -> Result<i32, CsvError> {
        unimplemented!()
    }

    fn read_end_of_line(&mut self, c: i32) -> Result<String, CsvError> {
        unimplemented!()
    }

    fn is_whitespace(&self, c: i32) -> bool {
        unimplemented!()
    }

    fn is_delimiter(&self, c: i32) -> bool {
        unimplemented!()
    }

    fn is_quote(&self, c: i32) -> bool {
        unimplemented!()
    }

    fn is_comment_start(&self, c: i32) -> bool {
        unimplemented!()
    }

    fn is_end_of_line(&self, c: i32) -> bool {
        unimplemented!()
    }

    /// Return the current position in the source.
    pub fn get_character_position(&self) -> u64 {
        self.reader.get_position()
    }
}
