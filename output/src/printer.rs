use std::io::Write;
use crate::error::CsvError;
use crate::format::CSVFormat;

/// Prints values in a CSV format to an output.
pub struct CSVPrinter<W: Write> {
    out: W,
    format: CSVFormat,
    new_record: bool,
}

impl<W: Write> CSVPrinter<W> {
    pub fn new(out: W, format: CSVFormat) -> Result<Self, CsvError> {
        unimplemented!()
    }

    /// Get the underlying output.
    pub fn get_out(&self) -> &W {
        &self.out
    }

    /// Print a single value.
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Print a comment line.
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Print a record separator (newline).
    pub fn println(&mut self) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Print a complete record.
    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Print multiple records.
    pub fn print_records<'a>(&mut self, records: impl IntoIterator<Item = &'a [Option<&'a str>]>) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Flush the output.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Close the output (flush if needed).
    pub fn close(self) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Print header comments and header record if configured.
    fn print_header_comments_and_header(&mut self) -> Result<(), CsvError> {
        unimplemented!()
    }
}
