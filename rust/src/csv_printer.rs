use std::io::Write;
use std::mem::ManuallyDrop;

use crate::constants;
use crate::csv_format::CsvFormat;
use crate::CsvError;

/// Prints values in a [`CsvFormat`] CSV format.
///
/// Values can be appended by calling [`print`](CsvPrinter::print) or
/// [`print_option`](CsvPrinter::print_option) (for nullable values).
/// Call [`println`](CsvPrinter::println) to end the current record, or use
/// [`print_record`](CsvPrinter::print_record) /
/// [`print_records`](CsvPrinter::print_records) to write whole records at once.
/// Comments are written via [`print_comment`](CsvPrinter::print_comment) when
/// the format has a comment marker configured.
///
/// Mirrors `CSVPrinter.java` — JDBC/ResultSet overloads are omitted (no JDBC
/// in std Rust).
pub struct CsvPrinter<W: Write> {
    out: W,
    format: CsvFormat,
    new_record: bool,
    record_count: u64,
}

impl<W: Write> CsvPrinter<W> {
    /// Creates a printer that writes to `out` following `format`.
    ///
    /// If the format has header comments they are printed immediately,
    /// and if the format has a header (and `skip_header_record` is false)
    /// the header record is printed as well.
    pub fn new(mut out: W, format: CsvFormat) -> Result<Self, CsvError> {
        // Print header comments if any
        if let Some(comments) = format.get_header_comments() {
            for comment in &comments {
                Self::write_comment(&format, &mut out, comment, &mut true)?;
            }
        }
        let mut new_record = true;
        // Print header record if configured
        if let Some(headers) = format.get_header() {
            if !format.get_skip_header_record() {
                for (i, h) in headers.iter().enumerate() {
                    format.print_value(h, &mut out, i == 0)?;
                }
                format.println(&mut out)?;
                new_record = true;
            }
        }
        Ok(CsvPrinter {
            out,
            format,
            new_record,
            record_count: 0,
        })
    }

    // ── Public API ─────────────────────────────────────────────────────────────

    /// Returns a reference to the underlying writer.
    pub fn get_out(&self) -> &W {
        &self.out
    }

    /// Returns the number of records printed (excludes comments and headers).
    pub fn get_record_count(&self) -> u64 {
        self.record_count
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        self.out.flush().map_err(CsvError::Io)
    }

    /// Closes the printer with an optional flush first.
    ///
    /// Because Rust writers are not closeable via a trait in std, this merely
    /// flushes; ownership of `W` can be recovered via [`into_inner`](CsvPrinter::into_inner).
    pub fn close(&mut self, flush: bool) -> Result<(), CsvError> {
        if flush || self.format.get_auto_flush() {
            self.flush()?;
        }
        Ok(())
    }

    /// Consumes the printer and returns the underlying writer.
    pub fn into_inner(self) -> W {
        // Use ManuallyDrop to move out of self without triggering Drop.
        let mut md = ManuallyDrop::new(self);
        // SAFETY: we prevent Drop from running via ManuallyDrop; `out` is valid
        // and not accessed after this point.
        unsafe { std::ptr::read(&mut md.out) }
    }

    /// Prints the record separator and increments the record count.
    pub fn println(&mut self) -> Result<(), CsvError> {
        self.format.println(&mut self.out)?;
        self.new_record = true;
        Ok(())
    }

    /// Prints `value` as the next field on the current record.
    /// The value is escaped or encapsulated as needed per the format.
    pub fn print(&mut self, value: &str) -> Result<(), CsvError> {
        self.format.print_value(value, &mut self.out, self.new_record)?;
        self.new_record = false;
        Ok(())
    }

    /// Prints an optional value: `None` is rendered as the configured null
    /// string (or empty), `Some(v)` is printed normally.
    pub fn print_option(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        match value {
            Some(v) => self.print(v),
            None => {
                self.format.print_null(&mut self.out, self.new_record)?;
                self.new_record = false;
                Ok(())
            }
        }
    }

    /// Prints a comment on a new line.
    ///
    /// Does nothing if the format has no comment marker.
    /// The comment character and a space are prepended to each line.
    /// Line breaks inside `comment` are detected and handled.
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        Self::write_comment(&self.format, &mut self.out, comment, &mut self.new_record)
    }

    /// Prints the given values as a single record followed by the record separator.
    ///
    /// Uses `IntoIterator` so callers can pass slices, `Vec`, etc.
    pub fn print_record<I, S>(&mut self, values: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for (i, v) in values.into_iter().enumerate() {
            self.format
                .print_value(v.as_ref(), &mut self.out, i == 0)?;
        }
        self.end_of_record()
    }

    /// Prints each element of `records` as a separate record.
    ///
    /// Each element must itself be iterable over string values.
    pub fn print_records<I, R, S>(&mut self, records: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = R>,
        R: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    // ── Private helpers ───────────────────────────────────────────────────────

    fn end_of_record(&mut self) -> Result<(), CsvError> {
        self.println()?;
        self.record_count += 1;
        Ok(())
    }

    /// Stateless helper so it can be called from `new` before `self` is formed.
    fn write_comment(
        format: &CsvFormat,
        out: &mut W,
        comment: &str,
        new_record: &mut bool,
    ) -> Result<(), CsvError> {
        let marker = match format.get_comment_marker() {
            Some(m) => m,
            None => return Ok(()),
        };

        if !*new_record {
            format.println(out)?;
            *new_record = true;
        }

        // Write marker + space prefix
        let mut buf = [0u8; 4];
        out.write_all(marker.encode_utf8(&mut buf).as_bytes())?;
        out.write_all(b" ")?;

        let chars: Vec<char> = comment.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            match c {
                constants::CR => {
                    // CRLF → treat as single line break
                    if i + 1 < chars.len() && chars[i + 1] == constants::LF {
                        i += 1;
                    }
                    format.println(out)?;
                    out.write_all(marker.encode_utf8(&mut buf).as_bytes())?;
                    out.write_all(b" ")?;
                }
                constants::LF => {
                    format.println(out)?;
                    out.write_all(marker.encode_utf8(&mut buf).as_bytes())?;
                    out.write_all(b" ")?;
                }
                _ => {
                    out.write_all(c.encode_utf8(&mut buf).as_bytes())?;
                }
            }
            i += 1;
        }
        format.println(out)?;
        *new_record = true;
        Ok(())
    }
}

impl<W: Write> Drop for CsvPrinter<W> {
    fn drop(&mut self) {
        // Best-effort flush; errors cannot propagate from drop.
        if self.format.get_auto_flush() {
            let _ = self.out.flush();
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_format::{Builder, CsvFormat};
    use crate::quote_mode::QuoteMode;

    fn make_buf_printer(format: CsvFormat) -> CsvPrinter<Vec<u8>> {
        CsvPrinter::new(Vec::new(), format).expect("printer construction failed")
    }

    fn output(p: CsvPrinter<Vec<u8>>) -> String {
        String::from_utf8(p.into_inner()).expect("output is valid UTF-8")
    }

    // ── print / println ───────────────────────────────────────────────────────

    #[test]
    fn print_two_values_then_println() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print("hello").unwrap();
        p.print("world").unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "hello,world\r\n");
    }

    #[test]
    fn print_value_with_embedded_comma_is_quoted() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print("a,b").unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "\"a,b\"\r\n");
    }

    #[test]
    fn print_value_with_embedded_quote() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print("say \"hi\"").unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "\"say \"\"hi\"\"\"\r\n");
    }

    // ── print_record ──────────────────────────────────────────────────────────

    #[test]
    fn print_record_slice() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print_record(["id", "name", "age"].iter().copied()).unwrap();
        assert_eq!(output(p), "id,name,age\r\n");
    }

    #[test]
    fn print_record_vec_owned() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print_record(vec!["A".to_string(), "B".to_string(), "C".to_string()])
            .unwrap();
        assert_eq!(output(p), "A,B,C\r\n");
    }

    #[test]
    fn print_record_increments_record_count() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        assert_eq!(p.get_record_count(), 0);
        p.print_record(["a", "b"].iter().copied()).unwrap();
        assert_eq!(p.get_record_count(), 1);
        p.print_record(["c", "d"].iter().copied()).unwrap();
        assert_eq!(p.get_record_count(), 2);
    }

    // ── print_records ─────────────────────────────────────────────────────────

    #[test]
    fn print_records_multiple_rows() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        let data = vec![
            vec!["A", "B", "C"],
            vec!["1", "2", "3"],
            vec!["A1", "B2", "C3"],
        ];
        p.print_records(data).unwrap();
        assert_eq!(output(p), "A,B,C\r\n1,2,3\r\nA1,B2,C3\r\n");
    }

    #[test]
    fn print_records_updates_record_count() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        let data: Vec<Vec<&str>> = vec![vec!["x"], vec!["y"]];
        p.print_records(data).unwrap();
        assert_eq!(p.get_record_count(), 2);
    }

    // ── print_comment ─────────────────────────────────────────────────────────

    #[test]
    fn print_comment_ignored_without_comment_marker() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print_comment("this should be ignored").unwrap();
        assert_eq!(output(p), "");
    }

    #[test]
    fn print_comment_simple() {
        let fmt = Builder::create()
            .set_comment_marker_char('#')
            .get()
            .unwrap();
        let mut p = make_buf_printer(fmt);
        p.print_comment("hello").unwrap();
        assert_eq!(output(p), "# hello\r\n");
    }

    #[test]
    fn print_comment_multi_line_with_lf() {
        let fmt = Builder::create()
            .set_comment_marker_char('#')
            .get()
            .unwrap();
        let mut p = make_buf_printer(fmt);
        p.print_comment("line1\nline2").unwrap();
        assert_eq!(output(p), "# line1\r\n# line2\r\n");
    }

    #[test]
    fn print_comment_multi_line_with_crlf() {
        let fmt = Builder::create()
            .set_comment_marker_char('#')
            .get()
            .unwrap();
        let mut p = make_buf_printer(fmt);
        p.print_comment("line1\r\nline2").unwrap();
        assert_eq!(output(p), "# line1\r\n# line2\r\n");
    }

    #[test]
    fn print_comment_after_partial_record_starts_new_line() {
        let fmt = Builder::create()
            .set_comment_marker_char('#')
            .get()
            .unwrap();
        let mut p = make_buf_printer(fmt);
        p.print("value").unwrap();
        p.print_comment("comment").unwrap();
        // The partial record line and then the comment line
        let result = output(p);
        assert!(result.contains("\r\n# comment\r\n"));
    }

    // ── header emission on construction ───────────────────────────────────────

    #[test]
    fn header_printed_on_construction() {
        let fmt = Builder::create()
            .set_header(Some(vec!["id".to_string(), "name".to_string()]))
            .get()
            .unwrap();
        let p = CsvPrinter::new(Vec::new(), fmt).unwrap();
        assert_eq!(output(p), "id,name\r\n");
    }

    #[test]
    fn header_skipped_when_skip_header_record() {
        let fmt = Builder::create()
            .set_header(Some(vec!["id".to_string(), "name".to_string()]))
            .set_skip_header_record(true)
            .get()
            .unwrap();
        let p = CsvPrinter::new(Vec::new(), fmt).unwrap();
        assert_eq!(output(p), "");
    }

    #[test]
    fn header_comment_printed_on_construction() {
        let fmt = Builder::create()
            .set_comment_marker_char('#')
            .set_header_comments(Some(vec!["This is a CSV file".to_string()]))
            .get()
            .unwrap();
        let p = CsvPrinter::new(Vec::new(), fmt).unwrap();
        assert_eq!(output(p), "# This is a CSV file\r\n");
    }

    #[test]
    fn header_comment_and_header_printed_on_construction() {
        let fmt = Builder::create()
            .set_comment_marker_char('#')
            .set_header_comments(Some(vec!["comment".to_string()]))
            .set_header(Some(vec!["col1".to_string(), "col2".to_string()]))
            .get()
            .unwrap();
        let p = CsvPrinter::new(Vec::new(), fmt).unwrap();
        assert_eq!(output(p), "# comment\r\ncol1,col2\r\n");
    }

    // ── print_option (nullable) ───────────────────────────────────────────────

    #[test]
    fn print_option_none_produces_empty() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print_option(None).unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "\r\n");
    }

    #[test]
    fn print_option_none_with_null_string() {
        let fmt = Builder::create()
            .set_null_string(Some("NULL".to_string()))
            .get()
            .unwrap();
        let mut p = make_buf_printer(fmt);
        p.print_option(None).unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "NULL\r\n");
    }

    #[test]
    fn print_option_some_behaves_like_print() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print_option(Some("hello")).unwrap();
        p.println().unwrap();
        assert_eq!(output(p), "hello\r\n");
    }

    // ── delimiter / separator ─────────────────────────────────────────────────

    #[test]
    fn tab_delimiter_format() {
        let mut p = make_buf_printer(CsvFormat::tdf());
        p.print_record(["a", "b", "c"].iter().copied()).unwrap();
        assert_eq!(output(p), "a\tb\tc\r\n");
    }

    #[test]
    fn lf_record_separator() {
        let fmt = Builder::create()
            .set_record_separator_char('\n')
            .get()
            .unwrap();
        let mut p = make_buf_printer(fmt);
        p.print_record(["a", "b"].iter().copied()).unwrap();
        assert_eq!(output(p), "a,b\n");
    }

    // ── trailing delimiter ────────────────────────────────────────────────────

    #[test]
    fn trailing_delimiter_appended() {
        let fmt = Builder::create()
            .set_trailing_delimiter(true)
            .get()
            .unwrap();
        let mut p = make_buf_printer(fmt);
        p.print_record(["a", "b"].iter().copied()).unwrap();
        assert_eq!(output(p), "a,b,\r\n");
    }

    // ── flush / close ─────────────────────────────────────────────────────────

    #[test]
    fn flush_succeeds() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print("x").unwrap();
        p.flush().unwrap();
    }

    #[test]
    fn close_with_flush_true_succeeds() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print("x").unwrap();
        p.close(true).unwrap();
    }

    #[test]
    fn into_inner_recovers_writer() {
        let mut p = make_buf_printer(CsvFormat::default_format());
        p.print_record(["1", "2"].iter().copied()).unwrap();
        let buf = p.into_inner();
        assert_eq!(buf, b"1,2\r\n");
    }

    // ── quote modes ───────────────────────────────────────────────────────────

    #[test]
    fn quote_mode_all_quotes_every_field() {
        let fmt = Builder::create()
            .set_quote_mode(Some(QuoteMode::All))
            .get()
            .unwrap();
        let mut p = make_buf_printer(fmt);
        p.print_record(["a", "b", "c"].iter().copied()).unwrap();
        assert_eq!(output(p), "\"a\",\"b\",\"c\"\r\n");
    }

    // ── get_record_count excludes header/comment ──────────────────────────────

    #[test]
    fn record_count_not_affected_by_header() {
        let fmt = Builder::create()
            .set_header(Some(vec!["id".to_string()]))
            .get()
            .unwrap();
        let mut p = CsvPrinter::new(Vec::new(), fmt).unwrap();
        // Header was auto-printed but should NOT be counted
        assert_eq!(p.get_record_count(), 0);
        p.print_record(["1"].iter().copied()).unwrap();
        assert_eq!(p.get_record_count(), 1);
    }

    #[test]
    fn record_count_not_affected_by_comments() {
        let fmt = Builder::create()
            .set_comment_marker_char('#')
            .get()
            .unwrap();
        let mut p = make_buf_printer(fmt);
        p.print_comment("a comment").unwrap();
        assert_eq!(p.get_record_count(), 0);
    }
}
