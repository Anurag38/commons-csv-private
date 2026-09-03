// SCAFFOLD STUB - replaced by t-001 tokenizer
use crate::error::CsvError;

pub struct ExtendedBufferedReader {
    _inner: Box<dyn std::io::Read>,
}

impl ExtendedBufferedReader {
    pub fn new(reader: Box<dyn std::io::Read>) -> Self {
        ExtendedBufferedReader { _inner: reader }
    }
    pub fn read(&mut self) -> Result<i32, CsvError> { Ok(-1) }
    pub fn get_last_char(&self) -> i32 { -1 }
    pub fn get_current_line_number(&self) -> i64 { 0 }
    pub fn get_position(&self) -> i64 { 0 }
}
