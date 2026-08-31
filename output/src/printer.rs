use std::io::{self, Write};
use crate::constants;
use crate::error::CsvError;
use crate::format::CsvFormat;

/// CSV printer (mirrors CSVPrinter.java).
pub struct CsvPrinter<W: Write> {
    pub(crate) out: W,
    pub(crate) format: CsvFormat,
    pub(crate) new_record: bool,
    pub(crate) record_count: u64,
}

impl<W: Write> CsvPrinter<W> {
    /// Creates a new printer wrapping `out` with the given `format`.
    /// Emits header comments and header row if configured.
    pub fn new(mut out: W, format: CsvFormat) -> Result<Self, CsvError> {
        // store a copy of the format (mirrors format.copy() in Java)
        let fmt = format.to_builder().get();

        let mut printer = CsvPrinter {
            out,
            format: fmt,
            new_record: true,
            record_count: 0,
        };

        // emit header comments
        if let Some(comments) = printer.format.header_comments().map(|s| s.to_vec()) {
            for comment in &comments {
                printer.print_comment(comment)?;
            }
        }

        // emit header row if set and not skipped
        let has_header = printer.format.headers().is_some();
        let skip = printer.format.skip_header_record();
        if has_header && !skip {
            let headers: Vec<String> = printer.format.headers().unwrap().to_vec();
            let values: Vec<Option<&str>> = headers.iter().map(|h| Some(h.as_str())).collect();
            printer.print_record(&values)?;
        }

        Ok(printer)
    }

    /// Prints a single value to the output.
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        self.format.print(value, &mut self.out, self.new_record)?;
        self.new_record = false;
        Ok(())
    }

    /// Prints a comment line if comment marker is configured.
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        if !self.new_record {
            self.println()?;
        }
        let marker = self.format.comment_marker().unwrap();
        // write marker + space
        let mut buf = [0u8; 4];
        let ms = marker.encode_utf8(&mut buf);
        self.out.write_all(ms.as_bytes()).map_err(CsvError::Io)?;
        self.out.write_all(constants::SP.to_string().as_bytes()).map_err(CsvError::Io)?;

        let chars: Vec<char> = comment.chars().collect();
        let len = chars.len();
        let mut i = 0usize;
        while i < len {
            let c = chars[i];
            match c {
                constants::CR => {
                    // skip following LF if present
                    if i + 1 < len && chars[i + 1] == constants::LF {
                        i += 1;
                    }
                    // falls through to LF case
                    self.println()?;
                    let ms2 = marker.encode_utf8(&mut buf);
                    self.out.write_all(ms2.as_bytes()).map_err(CsvError::Io)?;
                    self.out.write_all(constants::SP.to_string().as_bytes()).map_err(CsvError::Io)?;
                }
                constants::LF => {
                    self.println()?;
                    let ms2 = marker.encode_utf8(&mut buf);
                    self.out.write_all(ms2.as_bytes()).map_err(CsvError::Io)?;
                    self.out.write_all(constants::SP.to_string().as_bytes()).map_err(CsvError::Io)?;
                }
                _ => {
                    let cs = c.encode_utf8(&mut buf);
                    self.out.write_all(cs.as_bytes()).map_err(CsvError::Io)?;
                }
            }
            i += 1;
        }
        self.println()?;
        Ok(())
    }

    /// Prints a record terminator (record separator).
    pub fn println(&mut self) -> Result<(), CsvError> {
        self.format.println(&mut self.out)?;
        self.new_record = true;
        Ok(())
    }

    /// Prints all values as a single record followed by the record separator.
    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        for &value in values {
            self.print(value)?;
        }
        self.end_of_record()?;
        Ok(())
    }

    /// Prints all records from an iterable of iterables.
    pub fn print_records<I, R>(&mut self, records: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = R>,
        R: IntoIterator<Item = Option<String>>,
    {
        for record in records {
            let values: Vec<Option<String>> = record.into_iter().collect();
            let refs: Vec<Option<&str>> = values.iter().map(|v| v.as_deref()).collect();
            self.print_record(&refs)?;
        }
        Ok(())
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        self.out.flush().map_err(CsvError::Io)
    }

    /// Closes the printer (flushes if autoFlush or flush=true).
    pub fn close(mut self) -> Result<(), CsvError> {
        if self.format.auto_flush() {
            self.flush()?;
        }
        Ok(())
    }

    /// Returns a reference to the underlying writer.
    pub fn out(&self) -> &W {
        &self.out
    }

    /// Returns the number of records printed so far.
    pub fn record_count(&self) -> u64 {
        self.record_count
    }

    // ─── private ──────────────────────────────────────────────────────────────

    fn end_of_record(&mut self) -> Result<(), CsvError> {
        self.println()?;
        self.record_count += 1;
        Ok(())
    }
}
