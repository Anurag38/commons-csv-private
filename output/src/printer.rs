use std::io::Write;

use crate::error::CsvResult;
use crate::format::CsvFormat;

/// CSV printer that writes records to a writer.
/// Ported from CSVPrinter.java.
pub struct CsvPrinter<W: Write> {
    pub(crate) out: W,
    pub(crate) format: CsvFormat,
    pub(crate) record_count: i64,
    pub(crate) new_record: bool,
}

impl<W: Write> CsvPrinter<W> {
    /// Create a new printer writing to `out` with the given format.
    pub fn new(out: W, format: CsvFormat) -> CsvResult<Self> {
        unimplemented!("CsvPrinter::new — implemented by t-printer")
    }

    /// Print a single value (field) to the output.
    pub fn print(&mut self, value: Option<&str>) -> CsvResult<()> {
        unimplemented!("CsvPrinter::print — implemented by t-printer")
    }

    /// Print a comment line.
    pub fn print_comment(&mut self, comment: &str) -> CsvResult<()> {
        unimplemented!("CsvPrinter::print_comment — implemented by t-printer")
    }

    /// Print a record terminator (end the current record).
    pub fn println(&mut self) -> CsvResult<()> {
        unimplemented!("CsvPrinter::println — implemented by t-printer")
    }

    /// Print all values in the iterator as a single record.
    pub fn print_record<'a, I>(&mut self, values: I) -> CsvResult<()>
    where
        I: IntoIterator<Item = Option<&'a str>>,
    {
        unimplemented!("CsvPrinter::print_record — implemented by t-printer")
    }

    /// Print all rows, one record per inner iterator.
    pub fn print_records<'a, I, J>(&mut self, records: I) -> CsvResult<()>
    where
        I: IntoIterator<Item = J>,
        J: IntoIterator<Item = Option<&'a str>>,
    {
        unimplemented!("CsvPrinter::print_records — implemented by t-printer")
    }

    /// Flush the underlying writer.
    pub fn flush(&mut self) -> CsvResult<()> {
        unimplemented!("CsvPrinter::flush — implemented by t-printer")
    }

    /// Close the printer, flushing if configured.
    pub fn close(self) -> CsvResult<()> {
        unimplemented!("CsvPrinter::close — implemented by t-printer")
    }

    /// Returns the number of records written.
    pub fn record_count(&self) -> i64 {
        self.record_count
    }

    /// Returns a reference to the underlying writer.
    pub fn out(&self) -> &W {
        &self.out
    }
}
