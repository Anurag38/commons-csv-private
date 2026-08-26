use crate::{CsvFormat, ExtendedBufferedReader, Token, CsvError};

pub struct Lexer {
    pub(crate) format: CsvFormat,
    pub(crate) reader: ExtendedBufferedReader,
    pub(crate) first_eol: Option<String>,
}

pub fn new(format: &CsvFormat, reader: ExtendedBufferedReader) -> Lexer {
    Lexer {
        format: format.clone(),
        reader,
        first_eol: None,
    }
}

impl Lexer {
    pub fn next_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        todo!()
    }

    pub fn get_first_eol(&self) -> Option<String> {
        todo!()
    }

    pub fn get_current_line_number(&self) -> i64 {
        todo!()
    }
}
