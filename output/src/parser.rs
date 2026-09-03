// SCAFFOLD STUB - replaced by t-004 parser
use crate::error::CsvError;
use crate::format::CSVFormat;
use crate::record::CSVRecord;

pub struct CSVParser {
    _format: CSVFormat,
}

impl CSVParser {
    pub fn new(input: &str, format: CSVFormat) -> Result<Self, CsvError> {
        let _ = input;
        Ok(CSVParser { _format: format })
    }
    pub fn get_records(&mut self) -> Result<Vec<CSVRecord>, CsvError> { Ok(vec![]) }
    pub fn get_header_map(&self) -> Option<std::collections::HashMap<String, usize>> { None }
    pub fn get_first_end_of_line(&self) -> Option<String> { None }
}

impl Iterator for CSVParser {
    type Item = Result<CSVRecord, CsvError>;
    fn next(&mut self) -> Option<Self::Item> { None }
}
