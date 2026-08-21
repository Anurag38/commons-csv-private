use std::io::Write;

use crate::constants::{CR, LF, SP};
use crate::error::CsvResult;
use crate::format::print::print_value;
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
    /// Immediately emits header comments and header record if configured.
    pub fn new(out: W, format: CsvFormat) -> CsvResult<Self> {
        let mut printer = CsvPrinter {
            out,
            format: format.clone(),
            record_count: 0,
            new_record: true,
        };
        // Emit header comments
        if let Some(comments) = format.header_comments() {
            let comments: Vec<String> = comments.iter().cloned().collect();
            for comment in &comments {
                printer.print_comment(comment)?;
            }
        }
        // Emit header record
        if let Some(header) = format.header() {
            if !format.skip_header_record() {
                let header: Vec<String> = header.iter().cloned().collect();
                let values: Vec<Option<&str>> = header.iter().map(|s| Some(s.as_str())).collect();
                printer.print_record(values)?;
            }
        }
        Ok(printer)
    }

    /// Print a single value (field) to the output.
    pub fn print(&mut self, value: Option<&str>) -> CsvResult<()> {
        self.print_typed(value, false)
    }

    /// Print a single value with number-awareness.
    /// Faithful port of CSVPrinter.print(Object): CSVFormat.printWithQuotes NON_NUMERIC
    /// quotes iff !(object instanceof Number). Pass is_number=true for typed numeric values
    /// (integer/long/double/number) so NON_NUMERIC mode emits them unquoted.
    pub fn print_typed(&mut self, value: Option<&str>, is_number: bool) -> CsvResult<()> {
        let mut buf = String::new();
        print_value(&self.format, value, is_number, &mut buf, self.new_record);
        self.out.write_all(buf.as_bytes())?;
        self.new_record = false;
        Ok(())
    }

    /// Print a comment line.
    /// No-op if no comment marker is set.
    /// Does not increment record_count.
    pub fn print_comment(&mut self, comment: &str) -> CsvResult<()> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        let marker = self.format.comment_marker().unwrap();
        if !self.new_record {
            self.println()?;
        }
        self.out.write_all(&[marker as u8])?;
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
                    self.out.write_all(&[marker as u8])?;
                    self.out.write_all(&[SP as u8])?;
                }
                LF => {
                    self.println()?;
                    self.out.write_all(&[marker as u8])?;
                    self.out.write_all(&[SP as u8])?;
                }
                _ => {
                    let mut buf = [0u8; 4];
                    let s = c.encode_utf8(&mut buf);
                    self.out.write_all(s.as_bytes())?;
                }
            }
            i += 1;
        }
        self.println()?;
        Ok(())
    }

    /// Print a record terminator (end the current record).
    /// Sets new_record = true.
    pub fn println(&mut self) -> CsvResult<()> {
        // Write trailing delimiter if configured
        if self.format.trailing_delimiter() && !self.new_record {
            self.out.write_all(self.format.delimiter_string().as_bytes())?;
        }
        // Write record separator
        if let Some(sep) = self.format.record_separator() {
            self.out.write_all(sep.as_bytes())?;
        }
        self.new_record = true;
        Ok(())
    }

    /// Print all values in the iterator as a single record.
    pub fn print_record<'a, I>(&mut self, values: I) -> CsvResult<()>
    where
        I: IntoIterator<Item = Option<&'a str>>,
    {
        for value in values {
            self.print_typed(value, false)?;
        }
        self.end_of_record()?;
        Ok(())
    }

    /// Print a record where each field carries its own number-awareness flag.
    /// Faithful port of CSVPrinter.print(Object)'s instanceof Number check:
    /// CSVFormat.printWithQuotes NON_NUMERIC: quote = !(object instanceof Number).
    /// Each item is (value, is_number); is_number=true suppresses quoting under NON_NUMERIC.
    pub fn print_record_typed<'a, I>(&mut self, values: I) -> CsvResult<()>
    where
        I: IntoIterator<Item = (Option<&'a str>, bool)>,
    {
        for (value, is_number) in values {
            self.print_typed(value, is_number)?;
        }
        self.end_of_record()?;
        Ok(())
    }

    /// Print all rows, one record per inner iterator.
    pub fn print_records<'a, I, J>(&mut self, records: I) -> CsvResult<()>
    where
        I: IntoIterator<Item = J>,
        J: IntoIterator<Item = Option<&'a str>>,
    {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    /// Flush the underlying writer.
    pub fn flush(&mut self) -> CsvResult<()> {
        self.out.flush()?;
        Ok(())
    }

    /// Close the printer, flushing if auto_flush is configured.
    pub fn close(mut self) -> CsvResult<()> {
        if self.format.auto_flush() {
            self.flush()?;
        }
        Ok(())
    }

    /// Close the printer with explicit flush control.
    pub fn close_with_flush(mut self, flush: bool) -> CsvResult<()> {
        if flush || self.format.auto_flush() {
            self.flush()?;
        }
        Ok(())
    }

    /// Returns the number of records written (not including comments or headers).
    pub fn record_count(&self) -> i64 {
        self.record_count
    }

    /// Returns a reference to the underlying writer.
    pub fn out(&self) -> &W {
        &self.out
    }

    // --- private helpers ---

    /// Ends a record: calls println() and increments record_count.
    fn end_of_record(&mut self) -> CsvResult<()> {
        self.println()?;
        self.record_count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::builder::CsvFormatBuilder;

    fn default_format() -> CsvFormat {
        CsvFormatBuilder::new_default().build().unwrap()
    }

    fn format_with_record_sep(sep: &str) -> CsvFormat {
        CsvFormatBuilder::new_default()
            .set_record_separator_str(sep)
            .build()
            .unwrap()
    }

    fn make_printer(fmt: CsvFormat) -> CsvResult<CsvPrinter<Vec<u8>>> {
        CsvPrinter::new(Vec::new(), fmt)
    }

    fn output(p: CsvPrinter<Vec<u8>>) -> String {
        String::from_utf8(p.out).unwrap()
    }

    #[test]
    fn test_print_single_value() {
        let fmt = format_with_record_sep("\n");
        let mut p = make_printer(fmt).unwrap();
        p.print(Some("hello")).unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "hello\n");
    }

    #[test]
    fn test_print_multiple_values_delimiter() {
        let fmt = format_with_record_sep("\n");
        let mut p = make_printer(fmt).unwrap();
        p.print(Some("a")).unwrap();
        p.print(Some("b")).unwrap();
        p.print(Some("c")).unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "a,b,c\n");
    }

    #[test]
    fn test_print_null_value() {
        let fmt = CsvFormatBuilder::new_default()
            .set_record_separator_str("\n")
            .build()
            .unwrap();
        let mut p = make_printer(fmt).unwrap();
        p.print(None).unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "\n");
    }

    #[test]
    fn test_print_record() {
        let fmt = format_with_record_sep("\n");
        let mut p = make_printer(fmt).unwrap();
        p.print_record(vec![Some("a"), Some("b"), Some("c")]).unwrap();
        assert_eq!(output(p), "a,b,c\n");
    }

    #[test]
    fn test_record_count_increments() {
        let fmt = format_with_record_sep("\n");
        let mut p = make_printer(fmt).unwrap();
        assert_eq!(p.record_count(), 0);
        p.print_record(vec![Some("a")]).unwrap();
        assert_eq!(p.record_count(), 1);
        p.print_record(vec![Some("b")]).unwrap();
        assert_eq!(p.record_count(), 2);
    }

    #[test]
    fn test_println_new_record_flag() {
        let fmt = format_with_record_sep("\n");
        let mut p = make_printer(fmt).unwrap();
        assert!(p.new_record);
        p.print(Some("x")).unwrap();
        assert!(!p.new_record);
        p.println().unwrap();
        assert!(p.new_record);
    }

    #[test]
    fn test_print_comment_no_marker() {
        let fmt = CsvFormatBuilder::new_default()
            .set_record_separator_str("\n")
            .build()
            .unwrap();
        let mut p = make_printer(fmt).unwrap();
        p.print_comment("this is a comment").unwrap();
        // no comment marker set => no-op
        assert_eq!(output(p), "");
    }

    #[test]
    fn test_print_comment_with_marker() {
        let fmt = CsvFormatBuilder::new_default()
            .set_comment_marker(Some('#'))
            .set_record_separator_str("\r\n")
            .build()
            .unwrap();
        let mut p = make_printer(fmt).unwrap();
        p.print_comment("hello").unwrap();
        assert_eq!(output(p), "# hello\r\n");
    }

    #[test]
    fn test_print_comment_multiline() {
        let fmt = CsvFormatBuilder::new_default()
            .set_comment_marker(Some('#'))
            .set_record_separator_str("\r\n")
            .build()
            .unwrap();
        let mut p = make_printer(fmt).unwrap();
        p.print_comment("line1\nline2").unwrap();
        assert_eq!(output(p), "# line1\r\n# line2\r\n");
    }

    #[test]
    fn test_print_comment_crlf_counts_as_one_newline() {
        let fmt = CsvFormatBuilder::new_default()
            .set_comment_marker(Some('#'))
            .set_record_separator_str("\r\n")
            .build()
            .unwrap();
        let mut p = make_printer(fmt).unwrap();
        p.print_comment("line1\r\nline2").unwrap();
        assert_eq!(output(p), "# line1\r\n# line2\r\n");
    }

    #[test]
    fn test_print_comment_after_partial_record() {
        // If not at start of line, println first
        let fmt = CsvFormatBuilder::new_default()
            .set_comment_marker(Some('#'))
            .set_record_separator_str("\n")
            .build()
            .unwrap();
        let mut p = make_printer(fmt).unwrap();
        p.print(Some("data")).unwrap();
        p.print_comment("comment").unwrap();
        assert_eq!(output(p), "data\n# comment\n");
    }

    #[test]
    fn test_print_comment_does_not_increment_record_count() {
        let fmt = CsvFormatBuilder::new_default()
            .set_comment_marker(Some('#'))
            .set_record_separator_str("\n")
            .build()
            .unwrap();
        let mut p = make_printer(fmt).unwrap();
        p.print_comment("hi").unwrap();
        assert_eq!(p.record_count(), 0);
    }

    #[test]
    fn test_header_emitted_on_new() {
        let fmt = CsvFormatBuilder::new_default()
            .set_record_separator_str("\n")
            .set_header_vec(vec!["id".to_string(), "name".to_string()])
            .build()
            .unwrap();
        let p = CsvPrinter::new(Vec::new(), fmt).unwrap();
        assert_eq!(output(p), "id,name\n");
    }

    #[test]
    fn test_skip_header_record() {
        let fmt = CsvFormatBuilder::new_default()
            .set_record_separator_str("\n")
            .set_header_vec(vec!["id".to_string()])
            .set_skip_header_record(true)
            .build()
            .unwrap();
        let p = CsvPrinter::new(Vec::new(), fmt).unwrap();
        assert_eq!(output(p), "");
    }

    #[test]
    fn test_header_comment_emitted_on_new() {
        let fmt = CsvFormatBuilder::new_default()
            .set_comment_marker(Some('#'))
            .set_record_separator_str("\n")
            .set_header_comments(Some(vec!["my comment".to_string()]))
            .build()
            .unwrap();
        let p = CsvPrinter::new(Vec::new(), fmt).unwrap();
        assert_eq!(output(p), "# my comment\n");
    }

    #[test]
    fn test_non_numeric_typed_integer_unquoted() {
        // NON_NUMERIC mode: typed-integer field must be unquoted; adjacent string field quoted.
        // e.g. [{"__type":"integer","value":42},"abc"] -> 42,"abc"\r\n
        use crate::quote_mode::QuoteMode;
        let fmt = CsvFormatBuilder::new_default()
            .set_quote_mode(Some(QuoteMode::NON_NUMERIC))
            .set_record_separator_str("\r\n")
            .build()
            .unwrap();
        let mut p = make_printer(fmt).unwrap();
        p.print_record_typed(vec![
            (Some("42"), true),
            (Some("abc"), false),
        ]).unwrap();
        assert_eq!(output(p), "42,\"abc\"\r\n");
    }

    #[test]
    fn test_print_records_multiple() {
        let fmt = format_with_record_sep("\n");
        let mut p = make_printer(fmt).unwrap();
        let rows: Vec<Vec<Option<&str>>> = vec![
            vec![Some("a"), Some("b")],
            vec![Some("1"), Some("2")],
        ];
        p.print_records(rows).unwrap();
        assert_eq!(output(p), "a,b\n1,2\n");
    }

    #[test]
    fn test_println_no_record_separator() {
        let fmt = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .build()
            .unwrap();
        let mut p = make_printer(fmt).unwrap();
        p.print(Some("x")).unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "x");
    }

    #[test]
    fn test_trailing_delimiter() {
        let fmt = CsvFormatBuilder::new_default()
            .set_record_separator_str("\n")
            .set_trailing_delimiter(true)
            .build()
            .unwrap();
        let mut p = make_printer(fmt).unwrap();
        p.print(Some("a")).unwrap();
        p.print(Some("b")).unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "a,b,\n");
    }
}
