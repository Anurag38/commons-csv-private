use crate::constants;
use crate::csv_format::CsvFormat;
use crate::quote_mode::QuoteMode;
use std::io::{self, Write};

/// Prints values to a [`Write`] sink in a given [`CsvFormat`].
pub struct CsvPrinter<W: Write> {
    out: W,
    format: CsvFormat,
    new_record: bool,
    record_count: u64,
}

impl<W: Write> CsvPrinter<W> {
    /// Creates a new printer wrapping `out` and using `format`.
    ///
    /// Writes any configured header comments and the header record immediately.
    pub fn new(out: W, format: CsvFormat) -> io::Result<Self> {
        let mut printer = CsvPrinter {
            out,
            format,
            new_record: true,
            record_count: 0,
        };
        let comments = printer.format.get_header_comments().map(|c| c.to_vec());
        if let Some(comments) = comments {
            for comment in comments {
                printer.print_comment(&comment)?;
            }
        }
        let headers = printer.format.get_header().map(|h| h.to_vec());
        let skip = printer.format.get_skip_header_record();
        if let Some(headers) = headers {
            if !skip {
                for h in &headers {
                    printer.print_value(h)?;
                }
                printer.println()?;
            }
        }
        Ok(printer)
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }

    /// Closes the printer. Flushes first if `auto_flush` is set or `flush` is true.
    pub fn close(mut self, flush: bool) -> io::Result<()> {
        if flush || self.format.get_auto_flush() {
            self.out.flush()?;
        }
        Ok(())
    }

    /// Returns the number of data records printed (excludes comments and headers).
    pub fn get_record_count(&self) -> u64 {
        self.record_count
    }

    /// Provides access to the underlying writer.
    pub fn get_out(&self) -> &W {
        &self.out
    }

    /// Provides mutable access to the underlying writer.
    pub fn get_out_mut(&mut self) -> &mut W {
        &mut self.out
    }

    /// Consumes the printer, returning the underlying writer without flushing.
    pub fn into_inner(self) -> W {
        // Use ManuallyDrop to skip our Drop impl (which flushes on auto_flush).
        let me = std::mem::ManuallyDrop::new(self);
        // SAFETY: We're consuming `me` and never use it again.
        unsafe { std::ptr::read(&me.out) }
    }

    /// Prints `value` as the next string field on the current line.
    /// The value will be quoted/escaped according to the format's QuoteMode.
    pub fn print_value(&mut self, value: &str) -> io::Result<()> {
        if !self.new_record {
            write!(self.out, "{}", self.format.get_delimiter())?;
        }
        self.print_field(value, self.new_record, false)?;
        self.new_record = false;
        Ok(())
    }

    /// Prints a numeric value as the next field. Under `NonNumeric` mode, numeric values are
    /// not quoted.
    pub fn print_numeric(&mut self, value: &str) -> io::Result<()> {
        if !self.new_record {
            write!(self.out, "{}", self.format.get_delimiter())?;
        }
        self.print_field(value, self.new_record, true)?;
        self.new_record = false;
        Ok(())
    }

    /// Prints a null (absent) value. Uses the configured null_string, quoted under `All` mode.
    pub fn print_null(&mut self) -> io::Result<()> {
        if !self.new_record {
            write!(self.out, "{}", self.format.get_delimiter())?;
        }
        let quote_mode = self.format.get_quote_mode().unwrap_or(QuoteMode::Minimal);
        match self.format.get_null_string() {
            None => {
                // null with no null_string → empty string, no quoting
            }
            Some(ns) => {
                if quote_mode == QuoteMode::All {
                    let qc = self
                        .format
                        .get_quote_character()
                        .unwrap_or(constants::DOUBLE_QUOTE_CHAR);
                    write!(self.out, "{}{}{}", qc, ns, qc)?;
                } else {
                    write!(self.out, "{}", ns)?;
                }
            }
        }
        self.new_record = false;
        Ok(())
    }

    /// Prints the record separator (and trailing delimiter if configured).
    pub fn println(&mut self) -> io::Result<()> {
        if self.format.get_trailing_delimiter() {
            write!(self.out, "{}", self.format.get_delimiter())?;
        }
        if let Some(sep) = self.format.get_record_separator() {
            write!(self.out, "{}", sep)?;
        }
        self.new_record = true;
        Ok(())
    }

    /// Prints `values` as a complete record followed by the record separator.
    pub fn print_record<S: AsRef<str>>(&mut self, values: &[S]) -> io::Result<()> {
        for v in values {
            self.print_value(v.as_ref())?;
        }
        self.println()?;
        self.record_count += 1;
        Ok(())
    }

    /// Prints each element of `records` as a complete record.
    pub fn print_records<S, I, R>(&mut self, records: I) -> io::Result<()>
    where
        S: AsRef<str>,
        R: AsRef<[S]>,
        I: IntoIterator<Item = R>,
    {
        for record in records {
            self.print_record(record.as_ref())?;
        }
        Ok(())
    }

    /// Prints a comment line. If comments are disabled (no comment marker), does nothing.
    ///
    /// Multi-line comments are split at CR/LF boundaries; each line gets the marker prefix.
    pub fn print_comment(&mut self, comment: &str) -> io::Result<()> {
        let marker = match self.format.get_comment_marker() {
            None => return Ok(()),
            Some(m) => m,
        };
        if !self.new_record {
            self.println()?;
        }
        write!(self.out, "{}{}", marker, constants::SP)?;
        let mut chars = comment.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    self.println()?;
                    write!(self.out, "{}{}", marker, constants::SP)?;
                }
                '\n' => {
                    self.println()?;
                    write!(self.out, "{}{}", marker, constants::SP)?;
                }
                other => write!(self.out, "{}", other)?,
            }
        }
        self.println()?;
        Ok(())
    }

    // ── Internal quoting / escaping ──────────────────────────────────────────

    fn print_field(&mut self, value: &str, new_record: bool, is_numeric: bool) -> io::Result<()> {
        if self.format.is_quote_character_set() {
            self.print_with_quotes(value, new_record, is_numeric)
        } else if self.format.is_escape_character_set() {
            self.print_with_escapes(value)
        } else {
            write!(self.out, "{}", value)
        }
    }

    /// Core quoting logic — mirrors Java's `printWithQuotes(Object, CharSequence, Appendable, boolean)`.
    fn print_with_quotes(&mut self, value: &str, new_record: bool, is_numeric: bool) -> io::Result<()> {
        let quote_char = self
            .format
            .get_quote_character()
            .unwrap_or(constants::DOUBLE_QUOTE_CHAR);
        // If no separate escape char, escape by doubling the quote char.
        let escape_char = self.format.get_escape_character().unwrap_or(quote_char);
        let quote_mode = self.format.get_quote_mode().unwrap_or(QuoteMode::Minimal);
        let delim = self.format.get_delimiter().to_string();

        let should_quote = match quote_mode {
            QuoteMode::All | QuoteMode::AllNonNull => true,
            QuoteMode::NonNumeric => !is_numeric,
            QuoteMode::None => {
                return self.print_with_escapes(value);
            }
            QuoteMode::Minimal => {
                self.needs_quoting_minimal(value, new_record, quote_char, escape_char, &delim)
            }
        };

        if !should_quote {
            write!(self.out, "{}", value)?;
            return Ok(());
        }

        // Collect chars once for positional scanning
        let chars: Vec<char> = value.chars().collect();
        // Build byte-offset table so we can slice &str efficiently
        let byte_offsets: Vec<usize> = {
            let mut offs = Vec::with_capacity(chars.len() + 1);
            let mut o = 0usize;
            for c in &chars {
                offs.push(o);
                o += c.len_utf8();
            }
            offs.push(o);
            offs
        };

        write!(self.out, "{}", quote_char)?;
        // Java positions `pos` at the first triggering char; we just scan all chars.
        let mut start = 0usize; // char index of current flush start
        for (i, &c) in chars.iter().enumerate() {
            if c == quote_char || c == escape_char {
                // Flush the chunk before this char
                write!(self.out, "{}", &value[byte_offsets[start]..byte_offsets[i]])?;
                write!(self.out, "{}", escape_char)?;
                start = i; // restart from the matched char itself
            }
        }
        write!(self.out, "{}", &value[byte_offsets[start]..])?;
        write!(self.out, "{}", quote_char)?;
        Ok(())
    }

    /// Determines whether `value` needs quoting under Minimal mode.
    fn needs_quoting_minimal(
        &self,
        value: &str,
        new_record: bool,
        quote_char: char,
        escape_char: char,
        delim: &str,
    ) -> bool {
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();
        if len == 0 {
            // Always quote an empty first field (otherwise the line looks empty).
            return new_record;
        }
        let delim_chars: Vec<char> = delim.chars().collect();
        let dlen = delim_chars.len();

        let first = chars[0];
        // Quote if first char ≤ '#' (control chars), is whitespace, or is the comment marker.
        if (first as u32) <= (constants::COMMENT as u32)
            || first.is_whitespace()
            || (self.format.is_comment_marker_set()
                && Some(first) == self.format.get_comment_marker())
        {
            return true;
        }

        // Scan every char for specials
        for i in 0..len {
            let c = chars[i];
            if c == constants::LF
                || c == constants::CR
                || c == quote_char
                || c == escape_char
                || is_delimiter_at(&chars, i, &delim_chars, dlen)
            {
                return true;
            }
        }

        // Quote if the last char is a trim char or whitespace
        let last = chars[len - 1];
        if is_trim_char(last) || last.is_whitespace() {
            return true;
        }

        // For multi-char delimiters: quote if the value ends with a partial delimiter prefix
        if dlen >= 2 && ends_with_delimiter_prefix(&chars, &delim_chars) {
            return true;
        }

        false
    }

    /// Escape-only output (used when `QuoteMode::None` or no quote char configured).
    fn print_with_escapes(&mut self, value: &str) -> io::Result<()> {
        let escape = match self.format.get_escape_character() {
            None => return write!(self.out, "{}", value),
            Some(e) => e,
        };
        let quote_char = self.format.get_quote_character();
        let comment_marker = self.format.get_comment_marker();
        let delim = self.format.get_delimiter().to_string();
        let delim_chars: Vec<char> = delim.chars().collect();
        let dlen = delim_chars.len();

        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();
        // Build byte-offset table
        let byte_offsets: Vec<usize> = {
            let mut offs = Vec::with_capacity(len + 1);
            let mut o = 0usize;
            for c in &chars {
                offs.push(o);
                o += c.len_utf8();
            }
            offs.push(o);
            offs
        };

        let mut start = 0usize;
        let mut pos = 0usize;
        while pos < len {
            let c = chars[pos];
            let is_delim_start = is_delimiter_at(&chars, pos, &delim_chars, dlen);
            let is_cr = c == constants::CR;
            let is_lf = c == constants::LF;
            let is_comment = comment_marker.map_or(false, |cm| pos == 0 && c == cm);
            let needs_escape = is_cr
                || is_lf
                || c == escape
                || quote_char.map_or(false, |q| c == q)
                || is_delim_start
                || is_comment;

            if needs_escape {
                // Flush chunk before pos
                if pos > start {
                    write!(self.out, "{}", &value[byte_offsets[start]..byte_offsets[pos]])?;
                }
                let escaped = if is_lf {
                    'n'
                } else if is_cr {
                    'r'
                } else {
                    c
                };
                write!(self.out, "{}{}", escape, escaped)?;
                if is_delim_start {
                    // Escape remaining delimiter chars
                    for _k in 1..dlen {
                        pos += 1;
                        if pos < len {
                            write!(self.out, "{}{}", escape, chars[pos])?;
                        }
                    }
                }
                start = pos + 1;
            }
            pos += 1;
        }
        // Flush remainder
        if start < len {
            write!(self.out, "{}", &value[byte_offsets[start]..])?;
        }
        Ok(())
    }
}

impl<W: Write> Drop for CsvPrinter<W> {
    fn drop(&mut self) {
        if self.format.get_auto_flush() {
            let _ = self.out.flush();
        }
    }
}

// ── Free helper functions ────────────────────────────────────────────────────

fn is_trim_char(c: char) -> bool {
    (c as u32) <= (constants::SP as u32)
}

fn is_delimiter_at(chars: &[char], start: usize, delim: &[char], dlen: usize) -> bool {
    if dlen == 0 || chars[start] != delim[0] {
        return false;
    }
    if start + dlen > chars.len() {
        return false;
    }
    for i in 1..dlen {
        if chars[start + i] != delim[i] {
            return false;
        }
    }
    true
}

/// True if `chars` ends with a proper prefix of `delim` (for multi-char delimiters).
fn ends_with_delimiter_prefix(chars: &[char], delim: &[char]) -> bool {
    let dlen = delim.len();
    let vlen = chars.len();
    let start = vlen.saturating_sub(dlen - 1);
    for s in start..vlen {
        let mut matched = true;
        for j in 0..dlen {
            let idx = s + j;
            let vc = if idx < vlen { chars[idx] } else { delim[idx - vlen] };
            if vc != delim[j] {
                matched = false;
                break;
            }
        }
        if matched {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_format::{default_format, excel_format, mysql_format, Builder};
    use crate::quote_mode::QuoteMode;

    fn print_record_str(format: &CsvFormat, values: &[&str]) -> String {
        let buf = Vec::new();
        let mut printer = CsvPrinter::new(buf, format.clone()).unwrap();
        printer.print_record(values).unwrap();
        String::from_utf8(printer.into_inner()).unwrap()
    }

    fn print_single(format: &CsvFormat, value: &str) -> String {
        let buf = Vec::new();
        let mut printer = CsvPrinter::new(buf, format.clone()).unwrap();
        printer.print_value(value).unwrap();
        String::from_utf8(printer.into_inner()).unwrap()
    }

    // ── QuoteMode::All ──────────────────────────────────────────────────────

    #[test]
    fn quote_mode_all_quotes_every_field() {
        let fmt = Builder::new()
            .set_quote_mode(Some(QuoteMode::All))
            .build()
            .unwrap();
        assert_eq!(print_record_str(&fmt, &["a", "b", "c"]), "\"a\",\"b\",\"c\"\r\n");
    }

    #[test]
    fn quote_mode_all_empty_string() {
        let fmt = Builder::new()
            .set_quote_mode(Some(QuoteMode::All))
            .build()
            .unwrap();
        assert_eq!(print_record_str(&fmt, &[""]), "\"\"\r\n");
    }

    // ── QuoteMode::AllNonNull ───────────────────────────────────────────────

    #[test]
    fn quote_mode_all_non_null_quotes_values() {
        let fmt = Builder::new()
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap();
        assert_eq!(
            print_record_str(&fmt, &["hello", "world"]),
            "\"hello\",\"world\"\r\n"
        );
    }

    // ── QuoteMode::Minimal (default) ────────────────────────────────────────

    #[test]
    fn minimal_no_quote_needed() {
        assert_eq!(
            print_record_str(default_format(), &["hello", "world"]),
            "hello,world\r\n"
        );
    }

    #[test]
    fn minimal_quotes_when_contains_delimiter() {
        assert_eq!(print_record_str(default_format(), &["a,b"]), "\"a,b\"\r\n");
    }

    #[test]
    fn minimal_quotes_when_contains_newline() {
        assert_eq!(print_record_str(default_format(), &["a\nb"]), "\"a\nb\"\r\n");
    }

    #[test]
    fn minimal_quotes_when_contains_cr() {
        assert_eq!(print_record_str(default_format(), &["a\rb"]), "\"a\rb\"\r\n");
    }

    #[test]
    fn minimal_quotes_when_contains_inner_quote() {
        // Inner quote is doubled (escaped by the quote char itself)
        assert_eq!(
            print_record_str(default_format(), &["a\"b"]),
            "\"a\"\"b\"\r\n"
        );
    }

    #[test]
    fn minimal_quotes_empty_first_field() {
        assert_eq!(print_record_str(default_format(), &[""]), "\"\"\r\n");
    }

    #[test]
    fn minimal_no_quote_second_empty_field() {
        assert_eq!(print_record_str(default_format(), &["a", ""]), "a,\r\n");
    }

    #[test]
    fn minimal_quotes_leading_whitespace() {
        assert_eq!(print_record_str(default_format(), &[" a"]), "\" a\"\r\n");
    }

    #[test]
    fn minimal_quotes_trailing_whitespace() {
        assert_eq!(print_record_str(default_format(), &["a "]), "\"a \"\r\n");
    }

    // ── QuoteMode::NonNumeric ───────────────────────────────────────────────

    #[test]
    fn quote_mode_non_numeric_quotes_string_values() {
        let fmt = Builder::new()
            .set_quote_mode(Some(QuoteMode::NonNumeric))
            .build()
            .unwrap();
        assert_eq!(print_record_str(&fmt, &["abc"]), "\"abc\"\r\n");
    }

    #[test]
    fn quote_mode_non_numeric_does_not_quote_numerics() {
        let fmt = Builder::new()
            .set_quote_mode(Some(QuoteMode::NonNumeric))
            .build()
            .unwrap();
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, fmt).unwrap();
        p.print_numeric("42").unwrap();
        p.println().unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "42\r\n");
    }

    // ── QuoteMode::None (escape only) ───────────────────────────────────────

    #[test]
    fn quote_mode_none_escapes_delimiter() {
        let fmt = Builder::new()
            .set_escape_char('\\')
            .set_quote(None)
            .set_quote_mode(Some(QuoteMode::None))
            .build()
            .unwrap();
        assert_eq!(print_record_str(&fmt, &["a,b"]), "a\\,b\r\n");
    }

    #[test]
    fn quote_mode_none_escapes_newline() {
        let fmt = Builder::new()
            .set_escape_char('\\')
            .set_quote(None)
            .set_quote_mode(Some(QuoteMode::None))
            .build()
            .unwrap();
        assert_eq!(print_record_str(&fmt, &["a\nb"]), "a\\nb\r\n");
    }

    #[test]
    fn quote_mode_none_escapes_cr() {
        let fmt = Builder::new()
            .set_escape_char('\\')
            .set_quote(None)
            .set_quote_mode(Some(QuoteMode::None))
            .build()
            .unwrap();
        assert_eq!(print_record_str(&fmt, &["a\rb"]), "a\\rb\r\n");
    }

    // ── println ────────────────────────────────────────────────────────────

    #[test]
    fn println_writes_record_separator() {
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, default_format().clone()).unwrap();
        p.println().unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "\r\n");
    }

    #[test]
    fn println_with_trailing_delimiter() {
        let fmt = Builder::new()
            .set_trailing_delimiter(true)
            .build()
            .unwrap();
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, fmt).unwrap();
        p.print_value("a").unwrap();
        p.println().unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "a,\r\n");
    }

    #[test]
    fn no_record_separator_no_newline() {
        let fmt = Builder::new()
            .set_record_separator(None)
            .build()
            .unwrap();
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, fmt).unwrap();
        p.print_value("a").unwrap();
        p.println().unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "a");
    }

    // ── printComment ───────────────────────────────────────────────────────

    #[test]
    fn print_comment_ignored_when_no_marker() {
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, default_format().clone()).unwrap();
        p.print_comment("hello").unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "");
    }

    #[test]
    fn print_comment_with_marker() {
        let fmt = Builder::new()
            .set_comment_marker_char('#')
            .build()
            .unwrap();
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, fmt).unwrap();
        p.print_comment("hello").unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "# hello\r\n");
    }

    #[test]
    fn print_comment_multiline_lf() {
        let fmt = Builder::new()
            .set_comment_marker_char('#')
            .build()
            .unwrap();
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, fmt).unwrap();
        p.print_comment("line1\nline2").unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "# line1\r\n# line2\r\n");
    }

    #[test]
    fn print_comment_multiline_crlf() {
        let fmt = Builder::new()
            .set_comment_marker_char('#')
            .build()
            .unwrap();
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, fmt).unwrap();
        p.print_comment("line1\r\nline2").unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "# line1\r\n# line2\r\n");
    }

    #[test]
    fn print_comment_after_data_flushes_line() {
        let fmt = Builder::new()
            .set_comment_marker_char('#')
            .build()
            .unwrap();
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, fmt).unwrap();
        p.print_value("data").unwrap();
        p.print_comment("note").unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "data\r\n# note\r\n");
    }

    // ── printRecords ───────────────────────────────────────────────────────

    #[test]
    fn print_records_two_rows() {
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, default_format().clone()).unwrap();
        let records: Vec<Vec<&str>> = vec![vec!["a", "b"], vec!["1", "2"]];
        p.print_records(&records).unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "a,b\r\n1,2\r\n");
    }

    // ── record_count ───────────────────────────────────────────────────────

    #[test]
    fn record_count_increments_with_print_record() {
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, default_format().clone()).unwrap();
        assert_eq!(p.get_record_count(), 0);
        p.print_record(&["a", "b"]).unwrap();
        assert_eq!(p.get_record_count(), 1);
        p.print_record(&["c", "d"]).unwrap();
        assert_eq!(p.get_record_count(), 2);
    }

    // ── Predefined formats ─────────────────────────────────────────────────

    #[test]
    fn excel_format_simple() {
        assert_eq!(
            print_record_str(excel_format(), &["id", "name"]),
            "id,name\r\n"
        );
    }

    #[test]
    fn excel_format_field_with_comma() {
        assert_eq!(
            print_record_str(excel_format(), &["Smith, John", "doe"]),
            "\"Smith, John\",doe\r\n"
        );
    }

    #[test]
    fn mysql_format_tab_delimited() {
        assert_eq!(print_record_str(mysql_format(), &["a", "b"]), "a\tb\n");
    }

    #[test]
    fn mysql_format_escapes_tab_in_value() {
        assert_eq!(print_record_str(mysql_format(), &["a\tb"]), "a\\\tb\n");
    }

    // ── Quoting doubles quote char when no separate escape ──────────────────

    #[test]
    fn inner_quotes_are_doubled_by_default() {
        // Default format has no separate escape char → quote char is doubled
        assert_eq!(
            print_record_str(default_format(), &["say \"hi\""]),
            "\"say \"\"hi\"\"\"\r\n"
        );
    }

    // ── Null value handling ────────────────────────────────────────────────

    #[test]
    fn null_all_mode_quoted_null_string() {
        let fmt = Builder::new()
            .set_null_string(Some("NULL"))
            .set_quote_mode(Some(QuoteMode::All))
            .build()
            .unwrap();
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, fmt).unwrap();
        p.print_null().unwrap();
        p.println().unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "\"NULL\"\r\n");
    }

    #[test]
    fn null_minimal_mode_unquoted_null_string() {
        let fmt = Builder::new()
            .set_null_string(Some("NULL"))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap();
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, fmt).unwrap();
        p.print_null().unwrap();
        p.println().unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "NULL\r\n");
    }

    #[test]
    fn null_no_null_string_prints_empty() {
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, default_format().clone()).unwrap();
        p.print_null().unwrap();
        p.println().unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "\r\n");
    }

    // ── Header record on construction ──────────────────────────────────────

    #[test]
    fn header_record_printed_on_construction() {
        let fmt = Builder::new()
            .set_headers(Some(vec!["col1".to_string(), "col2".to_string()]))
            .build()
            .unwrap();
        let buf = Vec::new();
        let p = CsvPrinter::new(buf, fmt).unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "col1,col2\r\n");
    }

    #[test]
    fn header_record_skipped_when_configured() {
        let fmt = Builder::new()
            .set_headers(Some(vec!["col1".to_string(), "col2".to_string()]))
            .set_skip_header_record(true)
            .build()
            .unwrap();
        let buf = Vec::new();
        let p = CsvPrinter::new(buf, fmt).unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "");
    }

    // ── Header comments ────────────────────────────────────────────────────

    #[test]
    fn header_comments_printed_on_construction() {
        let fmt = Builder::new()
            .set_comment_marker_char('#')
            .set_header_comments(Some(vec!["generated file".to_string()]))
            .build()
            .unwrap();
        let buf = Vec::new();
        let p = CsvPrinter::new(buf, fmt).unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "# generated file\r\n");
    }

    // ── Escape-based format (no quoting) ───────────────────────────────────

    #[test]
    fn escape_only_normal_value_unescaped() {
        let fmt = Builder::new()
            .set_escape_char('\\')
            .set_quote(None)
            .set_quote_mode(Some(QuoteMode::None))
            .build()
            .unwrap();
        assert_eq!(print_record_str(&fmt, &["hello"]), "hello\r\n");
    }

    #[test]
    fn escape_only_escapes_escape_char() {
        let fmt = Builder::new()
            .set_escape_char('\\')
            .set_quote(None)
            .set_quote_mode(Some(QuoteMode::None))
            .build()
            .unwrap();
        assert_eq!(print_record_str(&fmt, &["a\\b"]), "a\\\\b\r\n");
    }

    // ── Multiple fields in a record ────────────────────────────────────────

    #[test]
    fn delimiter_between_fields() {
        assert_eq!(
            print_record_str(default_format(), &["a", "b", "c"]),
            "a,b,c\r\n"
        );
    }

    // ── print_single (just value, no println) ──────────────────────────────

    #[test]
    fn print_single_value_no_separator() {
        assert_eq!(print_single(default_format(), "hello"), "hello");
    }

    #[test]
    fn print_single_multiple_values_adds_delimiter() {
        let buf = Vec::new();
        let mut p = CsvPrinter::new(buf, default_format().clone()).unwrap();
        p.print_value("a").unwrap();
        p.print_value("b").unwrap();
        assert_eq!(String::from_utf8(p.into_inner()).unwrap(), "a,b");
    }
}
