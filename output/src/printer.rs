use std::io::Write;
use crate::error::{CsvError, Result};
use crate::format::CsvFormat;

/// CSV printer. Analog of Java's CSVPrinter.
pub struct CsvPrinter<W: Write> {
    out: W,
    format: CsvFormat,
    new_record: bool,
    record_count: u64,
}

impl<W: Write> CsvPrinter<W> {
    /// Creates a new printer writing to `out` with the specified format.
    pub fn new(out: W, format: CsvFormat) -> Result<Self> {
        let mut printer = CsvPrinter {
            out,
            format,
            new_record: true,
            record_count: 0,
        };
        // Print header comments
        if let Some(comments) = printer.format.header_comments().map(|c| c.to_vec()) {
            for comment in &comments {
                let c = comment.clone();
                printer.print_comment(&c)?;
            }
        }
        // Print header row if configured and not skipping
        if printer.format.headers().is_some() && !printer.format.is_skip_header_record() {
            let headers: Vec<String> = printer.format.headers().unwrap().to_vec();
            printer.print_record(headers)?;
        }
        Ok(printer)
    }

    /// Returns the format used by this printer.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    /// Returns the number of records printed (excludes headers and comments).
    pub fn record_count(&self) -> u64 {
        self.record_count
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
        if let Some(sep) = self.format.record_separator() {
            self.out.write_all(sep.as_bytes())?;
        }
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
        self.end_of_record()?;
        Ok(())
    }

    /// Ends the current record (trailing delimiter + record separator + increment count).
    fn end_of_record(&mut self) -> Result<()> {
        if self.format.is_trailing_delimiter() {
            self.out.write_all(self.format.delimiter_string().as_bytes())?;
        }
        self.println()?;
        self.record_count += 1;
        Ok(())
    }

    /// Public: finish the current record (call after printing all fields via print/print_null).
    /// Writes trailing delimiter (if configured) + record separator, increments record count.
    pub fn end_record(&mut self) -> Result<()> {
        self.end_of_record()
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

    /// Prints a comment line. No-op if comment marker not configured.
    /// Handles embedded CR, LF, and CRLF by starting new comment lines.
    pub fn print_comment(&mut self, comment: &str) -> Result<()> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        // End current record if mid-record
        if !self.new_record {
            self.println()?;
        }
        let marker = self.format.comment_marker().unwrap();
        self.out.write_all(&[marker as u8])?;
        self.out.write_all(b" ")?;

        let chars: Vec<char> = comment.chars().collect();
        let len = chars.len();
        let mut i = 0;
        while i < len {
            let c = chars[i];
            match c {
                '\r' => {
                    // CR or CRLF: start new comment line
                    if i + 1 < len && chars[i + 1] == '\n' {
                        i += 1; // skip LF
                    }
                    self.println()?;
                    self.out.write_all(&[marker as u8])?;
                    self.out.write_all(b" ")?;
                }
                '\n' => {
                    self.println()?;
                    self.out.write_all(&[marker as u8])?;
                    self.out.write_all(b" ")?;
                }
                _ => {
                    let mut buf = [0u8; 4];
                    let encoded = c.encode_utf8(&mut buf);
                    self.out.write_all(encoded.as_bytes())?;
                }
            }
            i += 1;
        }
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
        if self.format.is_auto_flush() {
            self.flush()?;
        }
        Ok(())
    }

    /// Returns a reference to the underlying writer.
    pub fn out(&self) -> &W {
        &self.out
    }
}
