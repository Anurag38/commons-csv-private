use std::io::Write;
use crate::error::Result;
use crate::format::CsvFormat;
use crate::record::CsvRecord;

/// CSV printer. Analog of Java's CSVPrinter.
pub struct CsvPrinter<W: Write> {
    out: W,
    format: CsvFormat,
    new_record: bool,
}

impl<W: Write> CsvPrinter<W> {
    /// Creates a new printer writing to `out` with the specified format.
    pub fn new(out: W, format: CsvFormat) -> Result<Self> {
        todo!("CsvPrinter::new")
    }

    /// Returns the format used by this printer.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    /// Prints a single value to the output.
    pub fn print(&mut self, value: &str) -> Result<()> {
        todo!("CsvPrinter::print")
    }

    /// Prints a null value.
    pub fn print_null(&mut self) -> Result<()> {
        todo!("CsvPrinter::print_null")
    }

    /// Prints a record separator / end-of-line.
    pub fn println(&mut self) -> Result<()> {
        todo!("CsvPrinter::println")
    }

    /// Prints all values as a single record and then prints a record separator.
    pub fn print_record<I, S>(&mut self, values: I) -> Result<()>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        todo!("CsvPrinter::print_record")
    }

    /// Prints multiple records.
    pub fn print_records<I, R>(&mut self, records: I) -> Result<()>
    where
        I: IntoIterator<Item = R>,
        R: IntoIterator<Item = String>,
    {
        todo!("CsvPrinter::print_records")
    }

    /// Prints a comment line.
    pub fn print_comment(&mut self, comment: &str) -> Result<()> {
        todo!("CsvPrinter::print_comment")
    }

    /// Prints header names.
    pub fn print_headers(&mut self) -> Result<()> {
        todo!("CsvPrinter::print_headers")
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<()> {
        todo!("CsvPrinter::flush")
    }

    /// Closes the printer, flushing if auto-flush is set.
    pub fn close(&mut self) -> Result<()> {
        todo!("CsvPrinter::close")
    }

    /// Returns a reference to the underlying writer.
    pub fn out(&self) -> &W {
        &self.out
    }
}
