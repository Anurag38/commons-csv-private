// SCAFFOLD STUB - replaced by t-001 tokenizer
use crate::error::CsvError;
use crate::format::CSVFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::Token;

pub struct Lexer {
    _format: CSVFormat,
    _reader: ExtendedBufferedReader,
}

impl Lexer {
    pub fn new(format: CSVFormat, reader: ExtendedBufferedReader) -> Self {
        Lexer { _format: format, _reader: reader }
    }
    pub fn next_token(&mut self, _token: &mut Token) -> Result<(), CsvError> {
        Ok(())
    }
    pub fn get_current_line_number(&self) -> i64 { 0 }
    pub fn get_character_position(&self) -> i64 { 0 }
}
