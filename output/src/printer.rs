use crate::error::Result;
use crate::format::CsvFormat;
use std::io::Write;

/// CSV printer, analogous to Java's CSVPrinter.
pub struct CsvPrinter<W: Write> {
    out: W,
    format: CsvFormat,
    new_record: bool,
    record_count: u64,
}

impl<W: Write> CsvPrinter<W> {
    /// Create a new CsvPrinter writing to the given writer with the given format.
    pub fn new(out: W, format: CsvFormat) -> Result<Self> {
        unimplemented!()
    }

    /// Print a single value, quoting as required by the format.
    pub fn print(&mut self, value: &str) -> Result<()> {
        unimplemented!()
    }

    /// Print a comment line.
    pub fn print_comment(&mut self, comment: &str) -> Result<()> {
        unimplemented!()
    }

    /// Print a record terminator (newline).
    pub fn println(&mut self) -> Result<()> {
        unimplemented!()
    }

    /// Print a full record (values separated by delimiters, followed by record separator).
    pub fn print_record(&mut self, values: &[&str]) -> Result<()> {
        unimplemented!()
    }

    /// Flush the underlying writer.
    pub fn flush(&mut self) -> Result<()> {
        unimplemented!()
    }

    /// Return the number of records printed.
    pub fn record_count(&self) -> u64 {
        self.record_count
    }

    /// Return a reference to the underlying writer.
    pub fn out(&self) -> &W {
        &self.out
    }

    /// Close the printer (flushing if auto_flush is set).
    pub fn close(self) -> Result<()> {
        unimplemented!()
    }
}
