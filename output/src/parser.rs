use std::collections::HashMap;
use std::io::{Read, Cursor};
use crate::error::CsvError;
use crate::format::CSVFormat;
use crate::record::CSVRecord;

/// CSV parser — produces CSVRecord values from a reader.
pub struct CSVParser<R: Read> {
    format: CSVFormat,
    lexer: crate::lexer::Lexer<R>,
    header_map: Option<HashMap<String, usize>>,
    record_number: u64,
    first_end_of_line: Option<String>,
    character_offset: u64,
}

impl<R: Read> CSVParser<R> {
    pub fn new(reader: R, format: CSVFormat) -> Result<Self, CsvError> {
        unimplemented!()
    }

    pub fn new_with_offset(reader: R, format: CSVFormat, character_offset: u64, record_number: u64) -> Result<Self, CsvError> {
        unimplemented!()
    }

    /// Get the header name-to-index map.
    pub fn get_header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_ref()
    }

    /// Get the current line number.
    pub fn get_current_line_number(&self) -> u64 {
        unimplemented!()
    }

    /// Get the record number of the last returned record.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Get all records.
    pub fn get_records(&mut self) -> Result<Vec<CSVRecord>, CsvError> {
        unimplemented!()
    }

    /// Get the first end-of-line sequence seen.
    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.first_end_of_line.as_deref()
    }

    /// Whether this parser is closed.
    pub fn is_closed(&self) -> bool {
        unimplemented!()
    }

    /// Close the parser.
    pub fn close(&mut self) -> Result<(), CsvError> {
        unimplemented!()
    }

    fn next_record(&mut self) -> Result<Option<CSVRecord>, CsvError> {
        unimplemented!()
    }

    fn add_record_value(&self, values: &mut Vec<Option<String>>, value: &str) {
        unimplemented!()
    }

    fn init_headers(&mut self) -> Result<(), CsvError> {
        unimplemented!()
    }
}

impl CSVParser<Cursor<String>> {
    pub fn parse_string(input: String, format: CSVFormat) -> Result<Self, CsvError> {
        unimplemented!()
    }
}

/// Iterator over records from a CSVParser.
pub struct CSVParserIter<'a, R: Read> {
    parser: &'a mut CSVParser<R>,
    current: Option<CSVRecord>,
    failed: bool,
}

impl<'a, R: Read> Iterator for CSVParserIter<'a, R> {
    type Item = Result<CSVRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        unimplemented!()
    }
}
