use std::io;
use crate::error::{CsvError, CsvResult};
use crate::format::CSVFormat;

/// CSV printer that writes records to an output writer.
/// Mirrors Java's CSVPrinter.
pub struct CSVPrinter<W: io::Write> {
    pub(crate) out: W,
    pub(crate) format: CSVFormat,
    pub(crate) record_count: u64,
    pub(crate) new_record: bool,
}

impl<W: io::Write> CSVPrinter<W> {
    /// Creates a new CSVPrinter writing to the given writer with the given format.
    pub fn new(mut out: W, format: CSVFormat) -> CsvResult<CSVPrinter<W>> {
        // Print header comments if present
        if let Some(ref comments) = format.header_comments.clone() {
            for comment in comments {
                let text = comment.as_deref().unwrap_or("");
                if format.is_commenting_enabled() {
                    let cm = format.get_comment_marker().unwrap();
                    out.write_all(&[cm as u8]).map_err(CsvError::from)?;
                    out.write_all(b" ").map_err(CsvError::from)?;
                    out.write_all(text.as_bytes()).map_err(CsvError::from)?;
                    if let Some(ref sep) = format.record_separator {
                        out.write_all(sep.as_bytes()).map_err(CsvError::from)?;
                    }
                }
            }
        }

        let mut printer = CSVPrinter {
            out,
            format,
            record_count: 0,
            new_record: true,
        };

        // Print headers if present and not skipped
        if let Some(headers) = printer.format.header.clone() {
            if !printer.format.get_skip_header_record() {
                let refs: Vec<Option<&str>> = headers.iter()
                    .map(|h| h.as_deref())
                    .collect();
                printer.print_record(&refs)?;
            }
        }

        if printer.format.get_auto_flush() {
            printer.out.flush().map_err(CsvError::from)?;
        }

        Ok(printer)
    }

    /// Returns a reference to the underlying writer.
    pub fn get_out(&self) -> &W {
        &self.out
    }

    /// Returns the number of records printed so far.
    pub fn get_record_count(&self) -> u64 {
        self.record_count
    }

    /// Prints a single value (adds delimiter if not start of record).
    pub fn print(&mut self, value: Option<&str>) -> CsvResult<()> {
        let new_record = self.new_record;
        if !new_record {
            self.out.write_all(self.format.delimiter.as_bytes()).map_err(CsvError::from)?;
        }
        let mut buf = String::new();
        self.format.print_value(value, &mut buf, new_record)?;
        self.out.write_all(buf.as_bytes()).map_err(CsvError::from)?;
        self.new_record = false;
        Ok(())
    }

    /// Prints a comment line.
    pub fn print_comment(&mut self, comment: &str) -> CsvResult<()> {
        if !self.format.is_commenting_enabled() {
            return Ok(());
        }
        // If we're mid-record, finish it first
        if !self.new_record {
            self.println()?;
        }
        let cm = self.format.get_comment_marker().unwrap();
        self.out.write_all(&[cm as u8]).map_err(CsvError::from)?;
        self.out.write_all(b" ").map_err(CsvError::from)?;
        // Write comment, replacing newlines with newline + comment_marker + space
        for line in comment.lines() {
            self.out.write_all(line.as_bytes()).map_err(CsvError::from)?;
        }
        if let Some(ref sep) = self.format.record_separator.clone() {
            self.out.write_all(sep.as_bytes()).map_err(CsvError::from)?;
        }
        self.new_record = true;
        if self.format.get_auto_flush() {
            self.out.flush().map_err(CsvError::from)?;
        }
        Ok(())
    }

    /// Prints a newline (end of record).
    pub fn println(&mut self) -> CsvResult<()> {
        if let Some(ref sep) = self.format.record_separator.clone() {
            self.out.write_all(sep.as_bytes()).map_err(CsvError::from)?;
        }
        self.new_record = true;
        if self.format.get_auto_flush() {
            self.out.flush().map_err(CsvError::from)?;
        }
        Ok(())
    }

    /// Prints a complete record (slice of optional str values).
    pub fn print_record(&mut self, values: &[Option<&str>]) -> CsvResult<()> {
        for value in values {
            self.print(*value)?;
        }
        // trailing delimiter before end-of-record
        if self.format.get_trailing_delimiter() {
            let delim = self.format.get_delimiter().to_string();
            self.out.write_all(delim.as_bytes()).map_err(CsvError::from)?;
        }
        self.println()?;
        self.record_count += 1;
        Ok(())
    }

    /// Prints multiple records (owned String values).
    pub fn print_records(&mut self, records: &[Vec<Option<String>>]) -> CsvResult<()> {
        for record in records {
            let refs: Vec<Option<&str>> = record.iter()
                .map(|v| v.as_deref())
                .collect();
            self.print_record(&refs)?;
        }
        Ok(())
    }

    /// Prints headers from the format.
    pub fn print_headers(&mut self) -> CsvResult<()> {
        if let Some(headers) = self.format.header.clone() {
            let refs: Vec<Option<&str>> = headers.iter()
                .map(|h| h.as_deref())
                .collect();
            self.print_record(&refs)?;
        }
        Ok(())
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> CsvResult<()> {
        self.out.flush().map_err(CsvError::from)
    }

    /// Closes the printer, optionally flushing first.
    pub fn close(mut self, flush: bool) -> CsvResult<()> {
        if flush {
            self.out.flush().map_err(CsvError::from)?;
        }
        Ok(())
    }
}

impl<W: io::Write> Drop for CSVPrinter<W> {
    fn drop(&mut self) {
        // Best-effort flush on drop
        let _ = self.out.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CSVFormat;
    use crate::quote_mode::QuoteMode;

    fn format_output(format: CSVFormat, records: &[Vec<Option<String>>]) -> String {
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, format).unwrap();
        printer.print_records(records).unwrap();
        drop(printer);
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn test_simple_record() {
        let result = format_output(
            CSVFormat::default_format(),
            &[vec![Some("a".into()), Some("b".into()), Some("c".into())]],
        );
        assert_eq!(result, "a,b,c\r\n");
    }

    #[test]
    fn test_null_value_no_null_string() {
        let result = format_output(
            CSVFormat::default_format(),
            &[vec![None, Some("b".into())]],
        );
        assert_eq!(result, ",b\r\n");
    }

    #[test]
    fn test_null_value_with_null_string() {
        let fmt = CSVFormat::default_format().builder()
            .set_null_string(Some("NULL"))
            .get().unwrap();
        let result = format_output(fmt, &[vec![None, Some("b".into())]]);
        assert_eq!(result, "NULL,b\r\n");
    }

    #[test]
    fn test_trailing_delimiter() {
        // Golden case: trailingDelimiter:true, records:[['a','b','c']] => 'a,b,c,\r\n'
        let fmt = CSVFormat::default_format().builder()
            .set_trailing_delimiter(true)
            .get().unwrap();
        let result = format_output(
            fmt,
            &[vec![Some("a".into()), Some("b".into()), Some("c".into())]],
        );
        assert_eq!(result, "a,b,c,\r\n");
    }

    #[test]
    fn test_empty_null_string_minimal_mode() {
        // Golden case: nullString="" in MINIMAL => bare empty field, not ""
        let fmt = CSVFormat::default_format().builder()
            .set_null_string(Some(""))
            .get().unwrap();
        let result = format_output(fmt, &[vec![None, Some("b".into())]]);
        assert_eq!(result, ",b\r\n");
    }

    #[test]
    fn test_null_string_all_non_null_mode_still_quotes() {
        // ALL_NON_NULL with nullString="" — null is skipped (AllNonNull skips null)
        // but non-null gets quoted
        let fmt = CSVFormat::default_format().builder()
            .set_null_string(Some(""))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .get().unwrap();
        let result = format_output(fmt, &[vec![None, Some("b".into())]]);
        // null => empty (AllNonNull skips null values but nullString="" → empty)
        // The null value with AllNonNull: per Java, AllNonNull quotes non-null only
        // null gets nullString written without quoting
        assert_eq!(result, ",\"b\"\r\n");
    }

    #[test]
    fn test_comment() {
        let fmt = CSVFormat::default_format().builder()
            .set_comment_marker(Some('#'))
            .get().unwrap();
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, fmt).unwrap();
        printer.print_comment("hello").unwrap();
        drop(printer);
        let result = String::from_utf8(buf).unwrap();
        assert_eq!(result, "# hello\r\n");
    }

    #[test]
    fn test_record_count() {
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, CSVFormat::default_format()).unwrap();
        printer.print_record(&[Some("a"), Some("b")]).unwrap();
        printer.print_record(&[Some("c"), Some("d")]).unwrap();
        assert_eq!(printer.get_record_count(), 2);
    }

    #[test]
    fn test_flush_and_close() {
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, CSVFormat::default_format()).unwrap();
        printer.print_record(&[Some("x")]).unwrap();
        printer.flush().unwrap();
        printer.close(true).unwrap();
    }

    #[test]
    fn test_auto_flush() {
        let fmt = CSVFormat::default_format().builder()
            .set_auto_flush(true)
            .get().unwrap();
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, fmt).unwrap();
        printer.print_record(&[Some("a")]).unwrap();
        drop(printer);
        assert_eq!(String::from_utf8(buf).unwrap(), "a\r\n");
    }

    #[test]
    fn test_print_multiple_values_then_println() {
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, CSVFormat::default_format()).unwrap();
        printer.print(Some("a")).unwrap();
        printer.print(Some("b")).unwrap();
        printer.println().unwrap();
        drop(printer);
        assert_eq!(String::from_utf8(buf).unwrap(), "a,b\r\n");
    }

    #[test]
    fn test_quote_value_with_comma() {
        let result = format_output(
            CSVFormat::default_format(),
            &[vec![Some("a,b".into()), Some("c".into())]],
        );
        assert_eq!(result, "\"a,b\",c\r\n");
    }
}
