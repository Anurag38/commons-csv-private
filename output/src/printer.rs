use std::io::Write;
use crate::error::{CsvError, Result};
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
        Ok(CsvPrinter { out, format, new_record: true })
    }

    /// Returns the format used by this printer.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    /// Prints a single value to the output.
    pub fn print(&mut self, value: &str) -> Result<()> {
        let v = if self.format.is_trim() { value.trim() } else { value };
        let mut buf = String::new();
        self.format.print_value(v, &mut buf, self.new_record)
            .map_err(|e| CsvError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
        self.out.write_all(buf.as_bytes())?;
        self.new_record = false;
        Ok(())
    }

    /// Prints a value without quoting (used for NON_NUMERIC numbers).
    pub fn print_raw(&mut self, value: &str) -> Result<()> {
        if !self.new_record {
            self.out.write_all(self.format.delimiter_string().as_bytes())?;
        }
        self.out.write_all(value.as_bytes())?;
        self.new_record = false;
        Ok(())
    }

    /// Prints a null value.
    pub fn print_null(&mut self) -> Result<()> {
        let mut buf = String::new();
        self.format.print_null_value(&mut buf, self.new_record)
            .map_err(|e| CsvError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
        self.out.write_all(buf.as_bytes())?;
        self.new_record = false;
        Ok(())
    }

    /// Prints a record separator / end-of-line.
    pub fn println(&mut self) -> Result<()> {
        let sep = self.format.record_separator().unwrap_or("\r\n");
        self.out.write_all(sep.as_bytes())?;
        self.new_record = true;
        Ok(())
    }

    /// Prints all values as a single record and then prints a record separator.
    pub fn print_record<I, S>(&mut self, values: I) -> Result<()>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for v in values {
            self.print(v.as_ref())?;
        }
        if self.format.is_trailing_delimiter() {
            self.out.write_all(self.format.delimiter_string().as_bytes())?;
        }
        self.println()
    }

    /// Prints multiple records.
    pub fn print_records<I, R>(&mut self, records: I) -> Result<()>
    where
        I: IntoIterator<Item = R>,
        R: IntoIterator<Item = String>,
    {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    /// Prints a comment line.
    pub fn print_comment(&mut self, comment: &str) -> Result<()> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        if !self.new_record {
            self.println()?;
        }
        let marker = self.format.comment_marker().unwrap();
        self.out.write_all(&[marker as u8])?;
        self.out.write_all(b" ")?;
        self.out.write_all(comment.as_bytes())?;
        self.println()?;
        Ok(())
    }

    /// Prints header names.
    pub fn print_headers(&mut self) -> Result<()> {
        if let Some(headers) = self.format.headers() {
            let h: Vec<String> = headers.to_vec();
            self.print_record(h)?;
        }
        Ok(())
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<()> {
        self.out.flush()?;
        Ok(())
    }

    /// Closes the printer, flushing if auto-flush is set.
    pub fn close(&mut self) -> Result<()> {
        self.flush()
    }

    /// Returns a reference to the underlying writer.
    pub fn out(&self) -> &W {
        &self.out
    }
}
