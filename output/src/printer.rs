use std::io::Write;
use crate::error::CsvError;
use crate::format::CsvFormat;

/// CSV printer — analog of Java's CSVPrinter.
pub struct CsvPrinter<W: Write> {
    writer: W,
    format: CsvFormat,
    /// Whether the current record is new (no fields printed yet).
    new_record: bool,
}

impl<W: Write> CsvPrinter<W> {
    /// Creates a new CsvPrinter writing to the given writer with the given format.
    pub fn new(writer: W, format: CsvFormat) -> Result<Self, CsvError> {
        Ok(CsvPrinter { writer, format, new_record: true })
    }

    /// Returns a reference to the format used by this printer.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    /// Prints a single field value.
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        // Full implementation provided by the printer task worker.
        let _ = value;
        unimplemented!("CsvPrinter::print — implemented by printer task")
    }

    /// Ends the current record by writing the record separator.
    pub fn println(&mut self) -> Result<(), CsvError> {
        // Full implementation provided by the printer task worker.
        unimplemented!("CsvPrinter::println — implemented by printer task")
    }

    /// Prints all values in an iterable as a record.
    pub fn print_record<'a, I>(&mut self, values: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = Option<&'a str>>,
    {
        for v in values {
            self.print(v)?;
        }
        self.println()
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        self.writer.flush().map_err(CsvError::Io)
    }

    /// Closes the printer, flushing if needed.
    pub fn close(mut self) -> Result<(), CsvError> {
        self.flush()
    }
}
