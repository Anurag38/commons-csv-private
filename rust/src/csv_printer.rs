use std::io::Write;

use crate::constants::{CR, LF, SP};
use crate::csv_format::CsvFormat;
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;

/// Prints values in CSV format to a `Write` sink.
pub struct CsvPrinter {
    out: Box<dyn Write>,
    format: CsvFormat,
    new_record: bool,
}

impl CsvPrinter {
    /// Creates a new printer writing to `out` using `format`.
    ///
    /// Prints header comments and header (if configured) on construction.
    pub fn new(out: Box<dyn Write>, format: CsvFormat) -> Result<Self, CsvError> {
        let mut printer = CsvPrinter {
            out,
            format: format.clone(),
            new_record: true,
        };

        if let Some(comments) = format.get_header_comments() {
            let comments: Vec<String> = comments.iter().cloned().collect();
            for line in &comments {
                printer.print_comment(line)?;
            }
        }

        if let Some(header) = format.get_header() {
            if !format.get_skip_header_record() {
                let header: Vec<String> = header.iter().cloned().collect();
                printer.print_record_str_slice(&header)?;
            }
        }

        Ok(printer)
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        self.out.flush().map_err(CsvError::Io)
    }

    /// Closes the printer, optionally flushing first.
    pub fn close(mut self, flush: bool) -> Result<(), CsvError> {
        if flush || self.format.get_auto_flush() {
            self.out.flush().map_err(CsvError::Io)?;
        }
        Ok(())
    }

    /// Returns a reference to the underlying writer.
    pub fn get_out(&self) -> &dyn Write {
        &*self.out
    }

    /// Prints a single value with quoting/escaping as needed.
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        let nr = self.new_record;
        self.do_print(value, nr)?;
        self.new_record = false;
        Ok(())
    }

    /// Outputs the record separator.
    pub fn println(&mut self) -> Result<(), CsvError> {
        self.write_record_separator()?;
        self.new_record = true;
        Ok(())
    }

    /// Prints a comment on a new line.
    ///
    /// Does nothing if no comment marker is set.
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        if !self.new_record {
            self.write_record_separator()?;
            self.new_record = true;
        }
        let marker = self.format.get_comment_marker().unwrap();
        write!(self.out, "{}{}", marker, SP).map_err(CsvError::Io)?;

        let chars: Vec<char> = comment.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            match c {
                CR => {
                    // skip LF in CRLF pair
                    if i + 1 < chars.len() && chars[i + 1] == LF {
                        i += 1;
                    }
                    self.write_record_separator()?;
                    let marker = self.format.get_comment_marker().unwrap();
                    write!(self.out, "{}{}", marker, SP).map_err(CsvError::Io)?;
                }
                LF => {
                    self.write_record_separator()?;
                    let marker = self.format.get_comment_marker().unwrap();
                    write!(self.out, "{}{}", marker, SP).map_err(CsvError::Io)?;
                }
                _ => {
                    write!(self.out, "{}", c).map_err(CsvError::Io)?;
                }
            }
            i += 1;
        }
        self.write_record_separator()?;
        self.new_record = true;
        Ok(())
    }

    /// Prints a record from an iterator of optional string values.
    pub fn print_record<'a, I>(&mut self, values: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = Option<&'a str>>,
    {
        let mut first = true;
        for v in values {
            self.do_print(v, first)?;
            first = false;
        }
        self.write_record_separator()?;
        self.new_record = true;
        Ok(())
    }

    /// Prints a record from a slice of owned string values.
    pub fn print_record_str_slice(&mut self, values: &[String]) -> Result<(), CsvError> {
        for (i, v) in values.iter().enumerate() {
            self.do_print(Some(v.as_str()), i == 0)?;
        }
        self.write_record_separator()?;
        self.new_record = true;
        Ok(())
    }

    /// Prints all records from an iterator of records.
    pub fn print_records<I, R>(&mut self, records: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = R>,
        R: IntoIterator<Item = Option<String>>,
    {
        for record in records {
            let vals: Vec<Option<String>> = record.into_iter().collect();
            for (i, v) in vals.iter().enumerate() {
                self.do_print(v.as_deref(), i == 0)?;
            }
            self.write_record_separator()?;
            self.new_record = true;
        }
        Ok(())
    }

    // ---- Internal helpers ----

    /// Write the trailing delimiter (if set) and record separator.
    fn write_record_separator(&mut self) -> Result<(), CsvError> {
        if self.format.get_trailing_delimiter() {
            let d = self.format.get_delimiter();
            write!(self.out, "{}", d).map_err(CsvError::Io)?;
        }
        if let Some(sep) = self.format.get_record_separator() {
            let sep = sep.to_string();
            self.out.write_all(sep.as_bytes()).map_err(CsvError::Io)?;
        }
        Ok(())
    }

    /// Core print logic matching Java's CSVFormat.print(Object, Appendable, boolean).
    fn do_print(&mut self, value: Option<&str>, new_record: bool) -> Result<(), CsvError> {
        // Build the char sequence from the value, matching Java's null handling.
        // is_null_object mirrors Java's `object == null` check in the private print().
        let (char_sequence, is_null_object) = self.build_char_sequence(value);

        let char_sequence = if self.format.get_trim() {
            char_sequence.trim().to_string()
        } else {
            char_sequence
        };

        // Write delimiter before non-first values
        if !new_record {
            let d = self.format.get_delimiter();
            write!(self.out, "{}", d).map_err(CsvError::Io)?;
        }

        if is_null_object {
            // Java: if (object == null) { out.append(value); }
            self.out
                .write_all(char_sequence.as_bytes())
                .map_err(CsvError::Io)?;
        } else if self.format.is_quote_character_set() {
            self.print_and_quote(value, &char_sequence, new_record)?;
        } else if self.format.is_escape_character_set() {
            self.print_and_escape(&char_sequence)?;
        } else {
            self.out
                .write_all(char_sequence.as_bytes())
                .map_err(CsvError::Io)?;
        }

        Ok(())
    }

    /// Resolve null handling and return (char_sequence, is_null_object).
    ///
    /// is_null_object=true means Java's `object == null`, so we write directly.
    fn build_char_sequence(&self, value: Option<&str>) -> (String, bool) {
        match value {
            None => {
                let null_string = self.format.get_null_string();
                if null_string.is_none() {
                    // No nullString configured → empty string, written directly
                    (String::new(), true)
                } else if self.format.get_quote_mode() == Some(QuoteMode::All) {
                    // QuoteMode.ALL + nullString: Java pre-builds quoteChar+nullString+quoteChar
                    // and writes it directly (object==null path).
                    let q = self.format.get_quote_character().unwrap_or('"');
                    let ns = null_string.unwrap();
                    (format!("{}{}{}", q, ns, q), true)
                } else {
                    // Other modes: write nullString directly
                    (null_string.unwrap().to_string(), true)
                }
            }
            Some(s) => (s.to_string(), false),
        }
    }

    /// Escape special characters without quoting (used when only escape char is set,
    /// or for QuoteMode::None).
    fn print_and_escape(&mut self, value: &str) -> Result<(), CsvError> {
        let escape = self.format.get_escape_character().unwrap();
        let delim = self.format.get_delimiter();
        let chars: Vec<char> = value.chars().collect();
        let end = chars.len();
        let mut start = 0usize;
        let mut pos = 0usize;

        while pos < end {
            let c = chars[pos];
            if c == CR || c == LF || c == delim || c == escape {
                // flush segment before this char
                if pos > start {
                    let seg: String = chars[start..pos].iter().collect();
                    self.out.write_all(seg.as_bytes()).map_err(CsvError::Io)?;
                }
                // Java remaps CR→'r' and LF→'n'
                let escaped = if c == LF {
                    'n'
                } else if c == CR {
                    'r'
                } else {
                    c
                };
                write!(self.out, "{}{}", escape, escaped).map_err(CsvError::Io)?;
                start = pos + 1;
            }
            pos += 1;
        }
        // flush remaining segment
        if pos > start {
            let seg: String = chars[start..pos].iter().collect();
            self.out.write_all(seg.as_bytes()).map_err(CsvError::Io)?;
        }
        Ok(())
    }

    /// Quoting logic matching Java's printAndQuote exactly.
    fn print_and_quote(
        &mut self,
        object: Option<&str>,
        value: &str,
        new_record: bool,
    ) -> Result<(), CsvError> {
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();
        let delim = self.format.get_delimiter();
        let quote_char = self.format.get_quote_character().unwrap();
        let quote_mode = self.format.get_quote_mode().unwrap_or(QuoteMode::Minimal);

        let mut quote = false;
        let mut pos = 0usize;
        let end = len;

        match quote_mode {
            QuoteMode::All | QuoteMode::AllNonNull => {
                quote = true;
            }
            QuoteMode::NonNumeric => {
                // In Rust we only receive strings; treat all as non-numeric → always quote
                quote = true;
            }
            QuoteMode::None => {
                // Use escape logic
                self.print_and_escape(value)?;
                return Ok(());
            }
            QuoteMode::Minimal => {
                if len == 0 {
                    // Empty token at start of line must be quoted
                    if new_record {
                        quote = true;
                    }
                } else {
                    let c = chars[pos];
                    // Characters <= '#' (0x23=COMMENT) at start trigger quoting
                    if (c as u32) <= ('#' as u32) {
                        quote = true;
                    } else {
                        while pos < end {
                            let c = chars[pos];
                            if c == LF || c == CR || c == quote_char || c == delim {
                                quote = true;
                                break;
                            }
                            pos += 1;
                        }
                        if !quote && end > 0 {
                            let c = chars[end - 1];
                            // Characters <= SP at end trigger quoting
                            if (c as u32) <= (SP as u32) {
                                quote = true;
                            }
                        }
                    }
                }

                if !quote {
                    self.out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
                    return Ok(());
                }
            }
        }

        // AllNonNull: don't quote null objects
        if quote_mode == QuoteMode::AllNonNull && object.is_none() {
            self.out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
            return Ok(());
        }

        if !quote {
            self.out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
            return Ok(());
        }

        // Write opening quote
        write!(self.out, "{}", quote_char).map_err(CsvError::Io)?;

        // pos is on the first char that caused encapsulation (for Minimal).
        // For ALL/AllNonNull/NonNumeric we start scanning from the beginning.
        if quote_mode != QuoteMode::Minimal {
            pos = 0;
        }
        let mut start = 0usize;

        while pos < end {
            let c = chars[pos];
            if c == quote_char {
                // Write up to and including this quote char, then restart from it
                // (effectively doubles the quote)
                let seg: String = chars[start..pos + 1].iter().collect();
                self.out.write_all(seg.as_bytes()).map_err(CsvError::Io)?;
                start = pos; // restart from this quote so it gets written again
            }
            pos += 1;
        }
        // Write remaining segment
        let seg: String = chars[start..pos].iter().collect();
        self.out.write_all(seg.as_bytes()).map_err(CsvError::Io)?;
        write!(self.out, "{}", quote_char).map_err(CsvError::Io)?;

        Ok(())
    }
}

impl Drop for CsvPrinter {
    fn drop(&mut self) {
        if self.format.get_auto_flush() {
            let _ = self.out.flush();
        }
    }
}

// ---- CsvFormat::print convenience impl (cycle-break, lives in this module) ----

impl CsvFormat {
    /// Creates a [`CsvPrinter`] that writes to `out` using this format.
    pub fn print(&self, out: Box<dyn Write>) -> Result<CsvPrinter, CsvError> {
        CsvPrinter::new(out, self.clone())
    }
}

// ---- Tests ----

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_format::CsvFormat;
    use crate::quote_mode::QuoteMode;

    /// Helper: create printer backed by a shared Vec, run f, return output string.
    fn with_printer<F>(format: CsvFormat, f: F) -> String
    where
        F: FnOnce(&mut CsvPrinter) -> Result<(), CsvError>,
    {
        use std::sync::{Arc, Mutex};

        struct SharedVec(Arc<Mutex<Vec<u8>>>);
        impl Write for SharedVec {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let data = Arc::new(Mutex::new(Vec::<u8>::new()));
        let data2 = data.clone();
        let mut printer = CsvPrinter::new(Box::new(SharedVec(data)), format).unwrap();
        f(&mut printer).unwrap();
        drop(printer);
        let bytes = data2.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn test_minimal_no_quoting_needed() {
        let fmt = CsvFormat::default_format();
        let out = with_printer(fmt, |p| {
            p.print(Some("hello"))?;
            p.print(Some("world"))?;
            p.println()
        });
        assert_eq!(out, "hello,world\r\n");
    }

    #[test]
    fn test_minimal_quotes_delimiter() {
        let fmt = CsvFormat::default_format();
        let out = with_printer(fmt, |p| {
            p.print(Some("hel,lo"))?;
            p.print(Some("world"))?;
            p.println()
        });
        assert_eq!(out, "\"hel,lo\",world\r\n");
    }

    #[test]
    fn test_minimal_quotes_newline() {
        let fmt = CsvFormat::default_format();
        let out = with_printer(fmt, |p| {
            p.print(Some("hel\nlo"))?;
            p.println()
        });
        assert_eq!(out, "\"hel\nlo\"\r\n");
    }

    #[test]
    fn test_minimal_quotes_embedded_quote() {
        let fmt = CsvFormat::default_format();
        let out = with_printer(fmt, |p| {
            p.print(Some("say \"hi\""))?;
            p.println()
        });
        assert_eq!(out, "\"say \"\"hi\"\"\"\r\n");
    }

    #[test]
    fn test_minimal_empty_first_field_quoted() {
        let fmt = CsvFormat::default_format();
        let out = with_printer(fmt, |p| {
            p.print(Some(""))?;
            p.print(Some("b"))?;
            p.println()
        });
        // empty first field must be quoted to disambiguate from empty record
        assert_eq!(out, "\"\",b\r\n");
    }

    #[test]
    fn test_minimal_empty_non_first_not_quoted() {
        let fmt = CsvFormat::default_format();
        let out = with_printer(fmt, |p| {
            p.print(Some("a"))?;
            p.print(Some(""))?;
            p.println()
        });
        assert_eq!(out, "a,\r\n");
    }

    #[test]
    fn test_quote_mode_all() {
        let fmt = CsvFormat::default_format().with_quote_mode(Some(QuoteMode::All));
        let out = with_printer(fmt, |p| {
            p.print(Some("hello"))?;
            p.print(Some("123"))?;
            p.println()
        });
        assert_eq!(out, "\"hello\",\"123\"\r\n");
    }

    #[test]
    fn test_quote_mode_all_null_with_null_string() {
        let fmt = CsvFormat::default_format()
            .with_quote_mode(Some(QuoteMode::All))
            .with_null_string(Some("NULL"));
        let out = with_printer(fmt, |p| {
            p.print(None)?;
            p.print(Some("val"))?;
            p.println()
        });
        // null + QuoteMode::All + nullString → "NULL","val"
        assert_eq!(out, "\"NULL\",\"val\"\r\n");
    }

    #[test]
    fn test_quote_mode_all_null_no_null_string() {
        let fmt = CsvFormat::default_format().with_quote_mode(Some(QuoteMode::All));
        let out = with_printer(fmt, |p| {
            p.print(None)?;
            p.print(Some("val"))?;
            p.println()
        });
        // null + no nullString → empty unquoted, then quoted val
        assert_eq!(out, ",\"val\"\r\n");
    }

    #[test]
    fn test_quote_mode_all_non_null_skips_null() {
        let fmt = CsvFormat::default_format()
            .with_quote_mode(Some(QuoteMode::AllNonNull))
            .with_null_string(Some(""));
        let out = with_printer(fmt, |p| {
            p.print(None)?;
            p.print(Some("val"))?;
            p.println()
        });
        // null → nullString unquoted; non-null → quoted
        assert_eq!(out, ",\"val\"\r\n");
    }

    #[test]
    fn test_quote_mode_non_numeric() {
        let fmt = CsvFormat::default_format().with_quote_mode(Some(QuoteMode::NonNumeric));
        let out = with_printer(fmt, |p| {
            p.print(Some("text"))?;
            p.print(Some("42"))?;
            p.println()
        });
        // All string values are quoted with NonNumeric
        assert_eq!(out, "\"text\",\"42\"\r\n");
    }

    #[test]
    fn test_quote_mode_none_uses_escape() {
        let fmt = CsvFormat::new_format(',')
            .with_escape(Some('\\'))
            .with_quote_mode(Some(QuoteMode::None));
        let out = with_printer(fmt, |p| {
            p.print(Some("hel,lo"))?;
            p.print(Some("wor\\ld"))?;
            p.println()
        });
        // delimiter and escape char are escaped, no record separator (none set)
        assert_eq!(out, "hel\\,lo,wor\\\\ld");
    }

    #[test]
    fn test_null_no_null_string() {
        let fmt = CsvFormat::default_format();
        let out = with_printer(fmt, |p| {
            p.print(None)?;
            p.print(Some("b"))?;
            p.println()
        });
        assert_eq!(out, ",b\r\n");
    }

    #[test]
    fn test_print_comment() {
        let fmt = CsvFormat::default_format().with_comment_marker(Some('#'));
        let out = with_printer(fmt, |p| p.print_comment("This is a comment"));
        assert_eq!(out, "# This is a comment\r\n");
    }

    #[test]
    fn test_print_comment_multiline() {
        let fmt = CsvFormat::default_format().with_comment_marker(Some('#'));
        let out = with_printer(fmt, |p| p.print_comment("line1\nline2"));
        assert_eq!(out, "# line1\r\n# line2\r\n");
    }

    #[test]
    fn test_print_comment_crlf() {
        let fmt = CsvFormat::default_format().with_comment_marker(Some('#'));
        let out = with_printer(fmt, |p| p.print_comment("line1\r\nline2"));
        assert_eq!(out, "# line1\r\n# line2\r\n");
    }

    #[test]
    fn test_print_comment_disabled() {
        let fmt = CsvFormat::default_format(); // no comment marker
        let out = with_printer(fmt, |p| p.print_comment("should not appear"));
        assert_eq!(out, "");
    }

    #[test]
    fn test_rfc4180_format() {
        let fmt = CsvFormat::rfc4180();
        let out = with_printer(fmt, |p| {
            p.print_record_str_slice(&[
                "Name".to_string(),
                "Age".to_string(),
                "City".to_string(),
            ])?;
            p.print_record_str_slice(&[
                "Alice".to_string(),
                "30".to_string(),
                "New York".to_string(),
            ])
        });
        assert_eq!(out, "Name,Age,City\r\nAlice,30,New York\r\n");
    }

    #[test]
    fn test_mysql_null_handling() {
        let fmt = CsvFormat::mysql();
        let out = with_printer(fmt, |p| {
            p.do_print(None, true)?;
            p.do_print(Some("hello"), false)?;
            p.write_record_separator()
        });
        // MySQL: tab-delimited, null="\\N", AllNonNull → null not quoted
        assert_eq!(out, "\\N\thello\n");
    }

    #[test]
    fn test_trailing_delimiter() {
        let fmt = CsvFormat::default_format().with_trailing_delimiter(true);
        let out = with_printer(fmt, |p| {
            p.print(Some("a"))?;
            p.print(Some("b"))?;
            p.println()
        });
        assert_eq!(out, "a,b,\r\n");
    }

    #[test]
    fn test_csv_format_print_convenience() {
        let fmt = CsvFormat::default_format();
        let buf = Box::new(std::io::Cursor::new(Vec::<u8>::new()));
        let _printer = fmt.print(buf).unwrap();
    }

    #[test]
    fn test_println_with_lf_separator() {
        let fmt = CsvFormat::default_format().with_record_separator_str(Some("\n"));
        let out = with_printer(fmt, |p| {
            p.print(Some("a"))?;
            p.println()
        });
        assert_eq!(out, "a\n");
    }

    #[test]
    fn test_minimal_char_at_start_below_hash_quoted() {
        // Characters <= '#' (0x23) at start cause quoting in MINIMAL
        let fmt = CsvFormat::default_format();
        let out = with_printer(fmt, |p| {
            p.print(Some("!hello"))?; // '!' = 0x21 <= '#' = 0x23
            p.println()
        });
        assert_eq!(out, "\"!hello\"\r\n");
    }

    #[test]
    fn test_minimal_trailing_space_quoted() {
        let fmt = CsvFormat::default_format();
        let out = with_printer(fmt, |p| {
            p.print(Some("hello "))?;
            p.println()
        });
        assert_eq!(out, "\"hello \"\r\n");
    }

    #[test]
    fn test_escape_only_format() {
        let fmt = CsvFormat::new_format(',').with_escape(Some('\\'));
        let out = with_printer(fmt, |p| {
            p.print(Some("a,b"))?;
            p.println()
        });
        // no record separator set → just escaped value
        assert_eq!(out, "a\\,b");
    }

    #[test]
    fn test_header_printed_on_construction() {
        let fmt = CsvFormat::default_format()
            .with_header(Some(vec!["A".to_string(), "B".to_string()]));
        let out = with_printer(fmt, |_p| Ok(()));
        assert_eq!(out, "A,B\r\n");
    }

    #[test]
    fn test_skip_header_record() {
        let fmt = CsvFormat::default_format()
            .with_header(Some(vec!["A".to_string(), "B".to_string()]))
            .with_skip_header_record(true);
        let out = with_printer(fmt, |_p| Ok(()));
        assert_eq!(out, "");
    }

    #[test]
    fn test_print_record_iter() {
        let fmt = CsvFormat::default_format();
        let values = vec![Some("a"), Some("b"), None, Some("d")];
        let out = with_printer(fmt, |p| p.print_record(values.into_iter()));
        assert_eq!(out, "a,b,,d\r\n");
    }

    #[test]
    fn test_tdf_format() {
        let fmt = CsvFormat::tdf();
        let out = with_printer(fmt, |p| {
            p.print(Some("col1"))?;
            p.print(Some("col2"))?;
            p.println()
        });
        assert_eq!(out, "col1\tcol2\r\n");
    }

    #[test]
    fn test_print_records_nested() {
        let fmt = CsvFormat::default_format();
        let records = vec![
            vec![Some("A".to_string()), Some("B".to_string())],
            vec![Some("1".to_string()), Some("2".to_string())],
        ];
        let out = with_printer(fmt, |p| p.print_records(records.into_iter()));
        assert_eq!(out, "A,B\r\n1,2\r\n");
    }

    #[test]
    fn test_escape_lf_cr() {
        let fmt = CsvFormat::new_format(',').with_escape(Some('\\'));
        let out = with_printer(fmt, |p| {
            p.print(Some("a\nb"))?;
            p.println()
        });
        assert_eq!(out, "a\\nb");
    }

    #[test]
    fn test_excel_format_empty_string() {
        let fmt = CsvFormat::excel();
        let out = with_printer(fmt, |p| {
            p.print(Some(""))?;
            p.print(Some("b"))?;
            p.println()
        });
        // excel uses MINIMAL quoting, empty first field → quoted
        assert_eq!(out, "\"\",b\r\n");
    }
}
