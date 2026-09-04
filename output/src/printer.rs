use std::io::Write;

use crate::constants::{CR, LF, SP};
use crate::error::Result;
use crate::format::CSVFormat;

/// Prints values in a CSV format.
///
/// Mirrors Java's `org.apache.commons.csv.CSVPrinter`.
pub struct CSVPrinter<W: Write> {
    out: W,
    format: CSVFormat,
    /// True if we just began a new record.
    new_record: bool,
}

impl<W: Write> CSVPrinter<W> {
    /// Creates a printer that will print values to the given writer following the CSVFormat.
    ///
    /// If header comments are configured, they are printed eagerly at construction.
    /// If a header is configured and skip_header_record is false, the header record
    /// is printed eagerly at construction.
    pub fn new(out: W, format: CSVFormat) -> Result<Self> {
        let mut printer = CSVPrinter {
            out,
            format,
            new_record: true,
        };

        // Print header comments eagerly (mirrors Java constructor)
        if let Some(comments) = printer.format.get_header_comments() {
            for line in comments {
                printer.print_comment(&line)?;
            }
        }

        // Print header record eagerly (unless skip_header_record)
        if let Some(header) = printer.format.get_header() {
            if !printer.format.get_skip_header_record() {
                let refs: Vec<&str> = header.iter().map(|s| s.as_str()).collect();
                printer.format.clone().print_record(&mut printer.out, &refs)?;
                printer.new_record = true;
            }
        }

        Ok(printer)
    }

    /// Gets a reference to the underlying writer.
    pub fn get_out(&self) -> &W {
        &self.out
    }

    /// Prints the string as the next value on the line.
    /// The value will be escaped or encapsulated as needed.
    pub fn print(&mut self, value: Option<&str>) -> Result<()> {
        self.format.print_value(value, &mut self.out, self.new_record)?;
        self.new_record = false;
        Ok(())
    }

    /// Prints a string value (non-null) as the next value on the line.
    pub fn print_str(&mut self, value: &str) -> Result<()> {
        self.format.print_str(value, &mut self.out, self.new_record)?;
        self.new_record = false;
        Ok(())
    }

    /// Prints a comment on a new line.
    ///
    /// Comments always begin on a new line. The comment marker and a space are
    /// prepended to each line within the comment. CR, LF, and CRLF within the
    /// comment string cause new comment lines to be started.
    ///
    /// If comments are disabled in the current CSV format this method does nothing.
    pub fn print_comment(&mut self, comment: &str) -> Result<()> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        if !self.new_record {
            self.println()?;
        }
        let marker = self.format.get_comment_marker().unwrap();
        write!(self.out, "{}{}", marker, SP)?;

        let chars: Vec<char> = comment.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            match c {
                CR => {
                    // Handle CRLF: skip the LF
                    if i + 1 < chars.len() && chars[i + 1] == LF {
                        i += 1;
                    }
                    self.println()?;
                    write!(self.out, "{}{}", marker, SP)?;
                }
                LF => {
                    self.println()?;
                    write!(self.out, "{}{}", marker, SP)?;
                }
                _ => {
                    write!(self.out, "{}", c)?;
                }
            }
            i += 1;
        }
        self.println()?;
        Ok(())
    }

    /// Outputs the record separator.
    pub fn println(&mut self) -> Result<()> {
        self.format.println(&mut self.out)?;
        self.new_record = true;
        Ok(())
    }

    /// Prints the given string values as a single record followed by the record separator.
    pub fn print_record(&mut self, values: &[&str]) -> Result<()> {
        let format = self.format.clone();
        format.print_record(&mut self.out, values)?;
        self.new_record = true;
        Ok(())
    }

    /// Prints the given string values as a single record, iterating over an iterable.
    pub fn print_record_iter<'a, I>(&mut self, values: I) -> Result<()>
    where
        I: IntoIterator<Item = &'a str>,
    {
        for value in values {
            self.print_str(value)?;
        }
        self.println()?;
        Ok(())
    }

    /// Prints all the given records. Each inner slice is printed as one record.
    pub fn print_records(&mut self, records: &[&[&str]]) -> Result<()> {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    /// Prints all the given records from a vector of string vectors.
    pub fn print_records_owned(&mut self, records: &[Vec<String>]) -> Result<()> {
        for record in records {
            let refs: Vec<&str> = record.iter().map(|s| s.as_str()).collect();
            self.print_record(&refs)?;
        }
        Ok(())
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<()> {
        self.out.flush()?;
        Ok(())
    }

    /// Closes the printer, flushing first if flush is true or auto_flush is enabled.
    pub fn close(mut self, flush: bool) -> Result<()> {
        if flush || self.format.get_auto_flush() {
            self.out.flush()?;
        }
        // The writer is dropped here, which closes it.
        Ok(())
    }
}

impl<W: Write> Drop for CSVPrinter<W> {
    fn drop(&mut self) {
        // Flush on drop if auto_flush is set (best-effort)
        if self.format.get_auto_flush() {
            let _ = self.out.flush();
        }
    }
}
