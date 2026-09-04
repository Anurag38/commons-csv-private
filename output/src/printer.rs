use std::io::Write;
use crate::constants::{CR, LF, SP};
use crate::error::CsvError;
use crate::format::CSVFormat;

/// Prints values in a CSV format to an output.
pub struct CSVPrinter<W: Write> {
    out: W,
    format: CSVFormat,
    new_record: bool,
}

impl<W: Write> CSVPrinter<W> {
    /// Create a new CSVPrinter, printing any configured header comments and header record.
    pub fn new(out: W, format: CSVFormat) -> Result<Self, CsvError> {
        let mut printer = CSVPrinter {
            out,
            format,
            new_record: true,
        };
        printer.print_header_comments_and_header()?;
        Ok(printer)
    }

    /// Get the underlying output.
    pub fn get_out(&self) -> &W {
        &self.out
    }

    /// Print a single value (None == null).
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        let (val_str, is_null) = match value {
            None => (self.format.null_string().unwrap_or(""), true),
            Some(s) => (s, false),
        };
        self.format.clone().print_value(val_str, &mut self.out, self.new_record, is_null, false)?;
        self.new_record = false;
        Ok(())
    }

    /// Print a comment line. Does nothing if comment marker is not set.
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        if !self.new_record {
            self.println()?;
        }
        let marker = self.format.comment_marker().unwrap();
        let mut mb = [0u8; 4];
        let ms = marker.encode_utf8(&mut mb);
        self.out.write_all(ms.as_bytes())?;
        self.out.write_all(&[SP as u8])?;

        let chars: Vec<char> = comment.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            match c {
                CR => {
                    if i + 1 < chars.len() && chars[i + 1] == LF {
                        i += 1;
                    }
                    self.println()?;
                    let mut mb2 = [0u8; 4];
                    let ms2 = marker.encode_utf8(&mut mb2);
                    self.out.write_all(ms2.as_bytes())?;
                    self.out.write_all(&[SP as u8])?;
                }
                LF => {
                    self.println()?;
                    let mut mb2 = [0u8; 4];
                    let ms2 = marker.encode_utf8(&mut mb2);
                    self.out.write_all(ms2.as_bytes())?;
                    self.out.write_all(&[SP as u8])?;
                }
                _ => {
                    let mut cb = [0u8; 4];
                    let cs = c.encode_utf8(&mut cb);
                    self.out.write_all(cs.as_bytes())?;
                }
            }
            i += 1;
        }
        self.println()?;
        Ok(())
    }

    /// Print a record separator (newline).
    pub fn println(&mut self) -> Result<(), CsvError> {
        let fmt = self.format.clone();
        fmt.println(&mut self.out)?;
        self.new_record = true;
        Ok(())
    }

    /// Print a complete record followed by the record separator.
    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        for (i, val) in values.iter().enumerate() {
            let (val_str, is_null) = match val {
                None => (self.format.null_string().unwrap_or(""), true),
                Some(s) => (*s, false),
            };
            self.format.clone().print_value(val_str, &mut self.out, i == 0, is_null, false)?;
        }
        self.println()?;
        Ok(())
    }

    /// Print multiple records.
    pub fn print_records<'a>(&mut self, records: impl IntoIterator<Item = &'a [Option<&'a str>]>) -> Result<(), CsvError> {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    /// Flush the output.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        self.out.flush()?;
        Ok(())
    }

    /// Close the output (flush if auto_flush is set).
    pub fn close(mut self) -> Result<(), CsvError> {
        if self.format.auto_flush() {
            self.out.flush()?;
        }
        Ok(())
    }

    /// Print header comments and header record if configured.
    fn print_header_comments_and_header(&mut self) -> Result<(), CsvError> {
        if let Some(comments) = self.format.header_comments().map(|c| c.to_vec()) {
            for line in &comments {
                self.print_comment(line)?;
            }
        }
        if let Some(header) = self.format.header().map(|h| h.to_vec()) {
            if !self.format.skip_header_record() {
                let vals: Vec<Option<&str>> = header.iter().map(|s| Some(s.as_str())).collect();
                self.print_record(&vals)?;
            }
        }
        Ok(())
    }
}
