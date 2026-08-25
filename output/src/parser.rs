use crate::error::Result;
use crate::format::CsvFormat;
use crate::record::CsvRecord;
use std::collections::HashMap;
use std::io::Read;

/// CSV parser, analogous to Java's CSVParser.
/// Implements Iterator<Item=Result<CsvRecord>>.
pub struct CsvParser<R: Read> {
    format: CsvFormat,
    lexer: crate::lexer::Lexer<R>,
    header_map: Option<HashMap<String, usize>>,
    header_names: Vec<String>,
    record_number: u64,
    header_comment: Option<String>,
    trailer_comment: Option<String>,
    first_end_of_line: Option<String>,
}

impl<R: Read> CsvParser<R> {
    /// Create a new CsvParser from a reader and format.
    pub fn new(reader: R, format: CsvFormat) -> Result<Self> {
        unimplemented!()
    }

    /// Parse a string and return a CsvParser.
    pub fn parse_str(input: &str, format: CsvFormat) -> Result<CsvParser<std::io::Cursor<Vec<u8>>>> {
        unimplemented!()
    }

    /// Return the header map (name → column index).
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_ref()
    }

    /// Return the list of header names (in order).
    pub fn header_names(&self) -> &[String] {
        &self.header_names
    }

    /// Return the current (last successfully read) line number.
    pub fn current_line_number(&self) -> u64 {
        unimplemented!()
    }

    /// Return the total record number of the last record returned.
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Return all remaining records as a Vec.
    pub fn records(&mut self) -> Result<Vec<CsvRecord>> {
        unimplemented!()
    }

    /// Return the header comment text, if any.
    pub fn header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Return the trailer comment text, if any.
    pub fn trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Return the first end-of-line sequence seen (e.g. "\n", "\r", "\r\n").
    pub fn first_end_of_line(&self) -> Option<&str> {
        self.first_end_of_line.as_deref()
    }

    /// Return true if the parser has been closed.
    pub fn is_closed(&self) -> bool {
        unimplemented!()
    }

    /// Close the parser.
    pub fn close(self) -> Result<()> {
        unimplemented!()
    }
}

impl<R: Read> Iterator for CsvParser<R> {
    type Item = Result<CsvRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        unimplemented!()
    }
}
