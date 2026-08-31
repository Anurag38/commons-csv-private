use std::io::Write;
use std::fmt;
use crate::format::CsvFormat;
use crate::error::CsvError;
use crate::enums::QuoteMode;

/// Adapter: wraps a `std::io::Write` as a `std::fmt::Write` so we can pass it
/// to `CsvFormat::print_value` (which requires `fmt::Write`).
struct WriteAdapter<'a, W: Write> {
    inner: &'a mut W,
    err: Option<std::io::Error>,
}

impl<'a, W: Write> WriteAdapter<'a, W> {
    fn new(inner: &'a mut W) -> Self {
        WriteAdapter { inner, err: None }
    }

    fn take_err(&mut self) -> Option<std::io::Error> {
        self.err.take()
    }
}

impl<'a, W: Write> fmt::Write for WriteAdapter<'a, W> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if self.err.is_some() {
            return Err(fmt::Error);
        }
        match self.inner.write_all(s.as_bytes()) {
            Ok(()) => Ok(()),
            Err(e) => {
                self.err = Some(e);
                Err(fmt::Error)
            }
        }
    }
}

/// CSV printer. Writes records using a CsvFormat.
pub struct CsvPrinter<W: Write> {
    out: W,
    format: CsvFormat,
    new_record: bool,
    record_count: u64,
}

impl<W: Write> CsvPrinter<W> {
    pub fn new(format: CsvFormat, out: W) -> Result<Self, CsvError> {
        let mut printer = CsvPrinter { out, format, new_record: true, record_count: 0 };
        // Print header comments
        if let Some(comments) = printer.format.header_comments.clone() {
            for comment in comments {
                printer.print_comment(&comment)?;
            }
        }
        // Print header row
        if let Some(headers) = printer.format.headers.clone() {
            if !printer.format.skip_header_record {
                let owned: Vec<Option<String>> = headers.into_iter().map(Some).collect();
                printer.print_record_owned(&owned)?;
            }
        }
        Ok(printer)
    }

    /// Print a single value (will be quoted/escaped as needed).
    /// `value` is None for null.
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        match value {
            None => {
                // null handling: always write raw (no quoting/escaping), per Java CSVFormat.print()
                // which does `out.append(value)` directly when object==null
                let null_str: String = {
                    let qm = self.format.quote_mode.unwrap_or(QuoteMode::MINIMAL);
                    if qm == QuoteMode::ALL {
                        self.format.quoted_null_string.clone()
                    } else if let Some(ns) = &self.format.null_string {
                        ns.clone()
                    } else {
                        // no null_string: empty field (just delimiter, no content)
                        if !self.new_record {
                            let delim = self.format.delimiter.clone();
                            self.out.write_all(delim.as_bytes()).map_err(io_err)?;
                        }
                        self.new_record = false;
                        return Ok(());
                    }
                };
                // emit delimiter if not at start of record, then write null_str raw
                if !self.new_record {
                    let delim = self.format.delimiter.clone();
                    self.out.write_all(delim.as_bytes()).map_err(io_err)?;
                }
                self.out.write_all(null_str.as_bytes()).map_err(io_err)?;
            }
            Some(v) => {
                let mut adapter = WriteAdapter::new(&mut self.out);
                let nr = self.new_record;
                self.format.print_value(v, &mut adapter, nr)
                    .map_err(|e| CsvError::new(e.to_string()))?;
                if let Some(e) = adapter.take_err() {
                    return Err(CsvError::new(e.to_string()));
                }
            }
        }

        self.new_record = false;
        Ok(())
    }

    /// Print the record separator (end of line).
    pub fn println(&mut self) -> Result<(), CsvError> {
        // trailing delimiter
        if self.format.trailing_delimiter {
            let delim = self.format.delimiter.clone();
            self.out.write_all(delim.as_bytes()).map_err(io_err)?;
        }
        // record separator via format
        {
            let mut adapter = WriteAdapter::new(&mut self.out);
            self.format.print_record_separator(&mut adapter)
                .map_err(|e| CsvError::new(e.to_string()))?;
            if let Some(e) = adapter.take_err() {
                return Err(CsvError::new(e.to_string()));
            }
        }
        self.new_record = true;
        Ok(())
    }

    fn end_of_record(&mut self) -> Result<(), CsvError> {
        self.println()?;
        self.record_count += 1;
        Ok(())
    }

    /// Print a complete record (slice of Option<&str>).
    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        for v in values {
            self.print(*v)?;
        }
        self.end_of_record()
    }

    /// Print a record from owned strings.
    pub fn print_record_owned(&mut self, values: &[Option<String>]) -> Result<(), CsvError> {
        for v in values {
            self.print(v.as_deref())?;
        }
        self.end_of_record()
    }

    /// Print a comment line. No-op if comment marker not configured.
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        let marker = match self.format.comment_marker {
            None => return Ok(()),
            Some(m) => m,
        };
        // ensure we're at start of record
        if !self.new_record {
            self.println()?;
        }
        // emit: marker + space + content, with internal newlines handled
        let mut buf = Vec::with_capacity(comment.len() + 4);
        buf.push(marker as u8);
        buf.push(b' ');
        let bytes = comment.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let c = bytes[i];
            if c == b'\r' {
                self.out.write_all(&buf).map_err(io_err)?;
                buf.clear();
                self.println()?;
                buf.push(marker as u8);
                buf.push(b' ');
                // skip \n if \r\n
                if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    i += 1;
                }
            } else if c == b'\n' {
                self.out.write_all(&buf).map_err(io_err)?;
                buf.clear();
                self.println()?;
                buf.push(marker as u8);
                buf.push(b' ');
            } else {
                buf.push(c);
            }
            i += 1;
        }
        self.out.write_all(&buf).map_err(io_err)?;
        self.println()?;
        Ok(())
    }

    /// Flush the underlying writer.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        self.out.flush().map_err(|e| CsvError::new(e.to_string()))
    }

    /// Close (flush + drop).
    pub fn close(mut self) -> Result<(), CsvError> {
        self.flush()
    }

    pub fn record_count(&self) -> u64 {
        self.record_count
    }

    /// Get a reference to the underlying writer.
    pub fn get_out(&self) -> &W {
        &self.out
    }
}

impl<W: Write> Drop for CsvPrinter<W> {
    fn drop(&mut self) {
        if self.format.is_auto_flush() {
            let _ = self.out.flush();
        }
    }
}

fn io_err(e: std::io::Error) -> CsvError {
    CsvError::new(e.to_string())
}
