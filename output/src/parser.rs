use std::io::Read;
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::record::CsvRecord;

/// CSV parser — analog of Java's CSVParser.
pub struct CsvParser<R: Read> {
    format: CsvFormat,
    _reader: R,
}

/// Builder for CsvParser.
pub struct CsvParserBuilder {
    format: CsvFormat,
}

impl CsvParserBuilder {
    pub fn new(format: CsvFormat) -> Self {
        CsvParserBuilder { format }
    }

    pub fn set_format(mut self, format: CsvFormat) -> Self {
        self.format = format; self
    }

    pub fn build<R: Read>(self, reader: R) -> Result<CsvParser<R>, CsvError> {
        Ok(CsvParser { format: self.format, _reader: reader })
    }
}

impl<R: Read> CsvParser<R> {
    /// Creates a new parser with the given format and reader.
    pub fn new(reader: R, format: CsvFormat) -> Result<Self, CsvError> {
        Ok(CsvParser { format, _reader: reader })
    }

    /// Returns a reference to the format used by this parser.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }
}

impl<R: Read> Iterator for CsvParser<R> {
    type Item = Result<CsvRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        // Full implementation provided by the parser task worker.
        unimplemented!("CsvParser::next — implemented by parser task")
    }
}
