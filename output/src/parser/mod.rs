use std::collections::HashMap;
use std::io::Read;

use crate::error::CsvResult;
use crate::format::CsvFormat;
use crate::record::CsvRecord;

/// CSV parser that reads records from a stream.
/// Ported from CSVParser.java.
pub struct CsvParser<R: Read> {
    pub(crate) format: CsvFormat,
    pub(crate) reader: R,
    pub(crate) header_map: Option<HashMap<String, usize>>,
    pub(crate) header_names: Option<Vec<String>>,
    pub(crate) record_number: i64,
    pub(crate) header_comment: Option<String>,
    pub(crate) trailer_comment: Option<String>,
}

impl<R: Read> CsvParser<R> {
    /// Create a new parser with the given reader and format.
    pub fn new(reader: R, format: CsvFormat) -> CsvResult<Self> {
        unimplemented!("CsvParser::new — implemented by t-parser")
    }

    /// Parse all remaining records into a Vec.
    pub fn records(&mut self) -> CsvResult<Vec<CsvRecord>> {
        unimplemented!("CsvParser::records — implemented by t-parser")
    }

    /// Return an iterator over records.
    pub fn iter(&mut self) -> impl Iterator<Item = CsvResult<CsvRecord>> + '_ {
        std::iter::from_fn(|| self.next_record().transpose())
    }

    /// Read the next record, or None at end-of-input.
    pub fn next_record(&mut self) -> CsvResult<Option<CsvRecord>> {
        unimplemented!("CsvParser::next_record — implemented by t-parser")
    }

    /// Returns the current record number (0 before any records read).
    pub fn record_number(&self) -> i64 {
        self.record_number
    }

    /// Returns the header map (name → column index), if headers are defined.
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_ref()
    }

    /// Returns the header names in order, if headers are defined.
    pub fn header_names(&self) -> Option<&[String]> {
        self.header_names.as_deref()
    }

    /// Returns the header comment, if any.
    pub fn header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Returns the trailer comment, if any.
    pub fn trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Returns true if the parser has been closed.
    pub fn is_closed(&self) -> bool {
        unimplemented!("CsvParser::is_closed — implemented by t-parser")
    }

    /// Close the parser and release resources.
    pub fn close(&mut self) -> CsvResult<()> {
        unimplemented!("CsvParser::close — implemented by t-parser")
    }
}
