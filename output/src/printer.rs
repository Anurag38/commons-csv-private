use std::io;
use crate::error::CsvError;
use crate::format::CsvFormat;

/// CSV printer, mirroring Java's `CSVPrinter`.
///
/// Writes records to a `Write` sink according to a `CsvFormat`.
pub struct CsvPrinter<W: io::Write> {
    pub(crate) writer: W,
    pub(crate) format: CsvFormat,
    pub(crate) new_record: bool,
}

impl<W: io::Write> CsvPrinter<W> {
    /// Creates a new `CsvPrinter`.
    pub fn new(writer: W, format: CsvFormat) -> Result<Self, CsvError> {
        todo!()
    }

    /// Prints a single field value.
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        todo!()
    }

    /// Finishes the current record (writes record separator).
    pub fn println(&mut self) -> Result<(), CsvError> {
        todo!()
    }

    /// Prints a complete record of values.
    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        todo!()
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        todo!()
    }
}
