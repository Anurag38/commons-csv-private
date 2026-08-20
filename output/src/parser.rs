use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::record::CsvRecord;

/// CSV parser, mirroring Java's `CSVParser`.
///
/// Parses a character stream into `CsvRecord` values according to a `CsvFormat`.
pub struct CsvParser<R: std::io::Read> {
    pub(crate) lexer: crate::lexer::Lexer<R>,
    pub(crate) format: CsvFormat,
    pub(crate) record_number: u64,
    pub(crate) header_map: Option<std::collections::HashMap<String, usize>>,
}

impl<R: std::io::Read> CsvParser<R> {
    /// Creates a new `CsvParser`.
    pub fn new(reader: R, format: CsvFormat) -> Result<Self, CsvError> {
        todo!()
    }

    /// Returns the next record, or `None` at end of input.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        todo!()
    }

    /// Returns an iterator over all records.
    pub fn records(self) -> Records<R> {
        todo!()
    }
}

/// Iterator over `CsvRecord`s produced by a `CsvParser`.
pub struct Records<R: std::io::Read> {
    parser: CsvParser<R>,
}

impl<R: std::io::Read> Iterator for Records<R> {
    type Item = Result<CsvRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        todo!()
    }
}
