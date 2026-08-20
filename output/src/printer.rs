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
    record_count: u64,
}

impl<W: io::Write> CsvPrinter<W> {
    /// Creates a new `CsvPrinter`.
    ///
    /// Mirrors `CSVPrinter(Appendable, CSVFormat)`: copies the format, prints
    /// any header comments, then (if a header is set and skip_header_record is
    /// false) prints the header record.
    pub fn new(writer: W, format: CsvFormat) -> Result<Self, CsvError> {
        let format = format.clone();
        let mut printer = CsvPrinter {
            writer,
            format,
            new_record: true,
            record_count: 0,
        };

        // Print header comments
        if let Some(comments) = printer.format.header_comments.clone() {
            for comment in &comments {
                printer.print_comment(Some(comment.as_str()))?;
            }
        }

        // Print header record
        let has_header = printer.format.headers.is_some();
        let skip = printer.format.skip_header_record;
        if has_header && !skip {
            let headers: Vec<String> = printer
                .format
                .headers
                .as_ref()
                .unwrap()
                .clone();
            let refs: Vec<Option<&str>> = headers.iter().map(|s| Some(s.as_str())).collect();
            printer.print_record(&refs)?;
        }

        Ok(printer)
    }

    /// Prints a single field value (mirrors `print(Object)`).
    ///
    /// Writes delimiter before the value unless this is the first field in a
    /// record, then delegates formatting to the CsvFormat print engine.
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        let mut buf = String::new();
        self.format.print_value(value, &mut buf, self.new_record)?;
        self.new_record = false;
        self.writer.write_all(buf.as_bytes()).map_err(CsvError::from)
    }

    /// Prints a comment on its own line(s).
    ///
    /// No-op when `comment` is `None` or the comment marker is not set.
    /// If not at the start of a record, finishes the current record first.
    /// Handles embedded CR, LF, CRLF by emitting `println()` and re-prefixing
    /// the marker for each new line.
    pub fn print_comment(&mut self, comment: Option<&str>) -> Result<(), CsvError> {
        let comment = match comment {
            Some(c) => c,
            None => return Ok(()),
        };
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        if !self.new_record {
            self.println()?;
        }
        let marker = self.format.comment_marker.unwrap();
        // Write marker + space
        self.writer
            .write_all(format!("{} ", marker).as_bytes())
            .map_err(CsvError::from)?;

        let chars: Vec<char> = comment.chars().collect();
        let len = chars.len();
        let mut i = 0usize;
        while i < len {
            let c = chars[i];
            match c {
                '\r' => {
                    // consume following LF if present
                    if i + 1 < len && chars[i + 1] == '\n' {
                        i += 1;
                    }
                    self.println()?;
                    self.writer
                        .write_all(format!("{} ", marker).as_bytes())
                        .map_err(CsvError::from)?;
                }
                '\n' => {
                    self.println()?;
                    self.writer
                        .write_all(format!("{} ", marker).as_bytes())
                        .map_err(CsvError::from)?;
                }
                _ => {
                    let mut tmp = [0u8; 4];
                    let s = c.encode_utf8(&mut tmp);
                    self.writer.write_all(s.as_bytes()).map_err(CsvError::from)?;
                }
            }
            i += 1;
        }
        self.println()
    }

    /// Finishes the current record (writes trailing delimiter if set, then
    /// record separator if set). Sets `new_record = true`.
    pub fn println(&mut self) -> Result<(), CsvError> {
        let mut buf = String::new();
        self.format.println_to(&mut buf);
        self.writer.write_all(buf.as_bytes()).map_err(CsvError::from)?;
        self.new_record = true;
        Ok(())
    }

    /// Prints a complete record followed by the record separator, then
    /// increments `record_count`.
    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        for &v in values {
            self.print(v)?;
        }
        self.end_of_record()
    }

    /// Prints multiple records from an iterator of record slices.
    ///
    /// Each element should be a slice of `Option<&str>` values.
    pub fn print_records<'a, I>(&mut self, records: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = &'a [Option<&'a str>]>,
    {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    /// Returns the number of records printed (not counting headers or comments).
    pub fn get_record_count(&self) -> u64 {
        self.record_count
    }

    /// Returns a reference to the underlying writer.
    pub fn get_out(&self) -> &W {
        &self.writer
    }

    /// Returns a mutable reference to the underlying writer.
    pub fn get_out_mut(&mut self) -> &mut W {
        &mut self.writer
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        self.writer.flush().map_err(CsvError::from)
    }

    /// Closes the printer, optionally flushing first.
    ///
    /// Mirrors `close(boolean flush)`. If `flush` is true OR
    /// `format.auto_flush` is true, flushes before returning.
    pub fn close(mut self, flush: bool) -> Result<(), CsvError> {
        if flush || self.format.auto_flush {
            self.flush()?;
        }
        Ok(())
    }

    // ─── Private ──────────────────────────────────────────────────────────────

    fn end_of_record(&mut self) -> Result<(), CsvError> {
        self.println()?;
        self.record_count += 1;
        Ok(())
    }
}
