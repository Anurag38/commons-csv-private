use std::collections::HashMap;
use std::io::Read;
use std::rc::Rc;
use crate::error::Result;
use crate::format::CsvFormat;
use crate::lexer::Lexer;
use crate::record::CsvRecord;
use crate::token::Token;

/// CSV parser. Analog of Java's CSVParser.
pub struct CsvParser<R: Read> {
    lexer: Lexer<R>,
    format: CsvFormat,
    header_map: Option<Rc<HashMap<String, usize>>>,
    header_names: Vec<String>,
    record_number: u64,
    /// Reusable token buffer.
    reuse_token: Token,
    /// Whether the parser has been started (header read, etc.).
    started: bool,
}

impl<R: Read> CsvParser<R> {
    /// Creates a new parser reading from the given reader.
    pub fn new(reader: R, format: CsvFormat) -> Result<Self> {
        todo!("CsvParser::new")
    }

    /// Returns the format used by this parser.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    /// Returns the header map (column name → index), if headers were set.
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_deref()
    }

    /// Returns the header names, in order.
    pub fn header_names(&self) -> &[String] {
        &self.header_names
    }

    /// Returns the number of records parsed so far.
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the current line number in the source.
    pub fn current_line_number(&self) -> u64 {
        todo!("CsvParser::current_line_number")
    }

    /// Returns the character position of the current record.
    pub fn character_position(&self) -> u64 {
        todo!("CsvParser::character_position")
    }

    /// Parses and returns the next record, or None at EOF.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>> {
        todo!("CsvParser::next_record")
    }

    /// Parses all remaining records into a Vec.
    pub fn records(self) -> Result<Vec<CsvRecord>> {
        todo!("CsvParser::records")
    }

    /// Closes the parser and its underlying reader.
    pub fn close(&mut self) -> Result<()> {
        todo!("CsvParser::close")
    }
}

/// Iterator over CSV records.
pub struct CsvParserIter<R: Read> {
    parser: CsvParser<R>,
}

impl<R: Read> Iterator for CsvParserIter<R> {
    type Item = Result<CsvRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        todo!("CsvParserIter::next")
    }
}

impl<R: Read> IntoIterator for CsvParser<R> {
    type Item = Result<CsvRecord>;
    type IntoIter = CsvParserIter<R>;

    fn into_iter(self) -> Self::IntoIter {
        CsvParserIter { parser: self }
    }
}
