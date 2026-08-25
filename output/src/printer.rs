use crate::error::{CsvError, Result};
use crate::format::CsvFormat;
use crate::quote_mode::QuoteMode;
use std::io::Write;

/// CSV printer, analogous to Java's CSVPrinter.
pub struct CsvPrinter<W: Write> {
    out: W,
    format: CsvFormat,
    new_record: bool,
    record_count: u64,
}

impl<W: Write> CsvPrinter<W> {
    /// Create a new CsvPrinter writing to the given writer with the given format.
    pub fn new(out: W, format: CsvFormat) -> Result<Self> {
        let mut printer = CsvPrinter {
            out,
            format,
            new_record: true,
            record_count: 0,
        };
        // Print header comments then header if configured
        let fmt = printer.format.clone();
        for comment in fmt.get_header_comments() {
            printer.print_comment(comment)?;
        }
        if let Some(headers) = fmt.get_header() {
            if !headers.is_empty() && !fmt.get_skip_header_record() {
                let hdrs: Vec<&str> = headers.iter().map(|s| s.as_str()).collect();
                printer.print_record(&hdrs)?;
            }
        }
        Ok(printer)
    }

    /// Print a single value (Option<&str> where None = null).
    pub fn print_opt(&mut self, value: Option<&str>) -> Result<()> {
        if !self.new_record {
            let delim = self.format.get_delimiter().to_string();
            self.out.write_all(delim.as_bytes()).map_err(CsvError::Io)?;
        }
        self.new_record = false;

        match value {
            None => {
                // Print null_string (unquoted)
                if let Some(ns) = self.format.get_null_string() {
                    let ns = ns.to_string();
                    self.out.write_all(ns.as_bytes()).map_err(CsvError::Io)?;
                }
            }
            Some(val) => {
                self.print_and_quote(val, false)?;
            }
        }
        Ok(())
    }

    /// Print a single non-null value.
    pub fn print(&mut self, value: &str) -> Result<()> {
        self.print_opt(Some(value))
    }

    fn print_and_quote(&mut self, value: &str, _is_first_field: bool) -> Result<()> {
        let quote_mode = self.format.get_quote_mode().unwrap_or(QuoteMode::Minimal);
        let quote_char = self.format.get_quote_character();
        let escape_char = self.format.get_escape_character();
        let delimiter = self.format.get_delimiter().to_string();

        match quote_mode {
            QuoteMode::None_ => {
                // No quoting - escape special chars with escape char
                let esc = escape_char.unwrap_or('\\');
                let escaped = escape_value(value, esc, &delimiter, quote_char);
                self.out.write_all(escaped.as_bytes()).map_err(CsvError::Io)?;
            }
            QuoteMode::All => {
                // Always quote (if quote char is set)
                if let Some(q) = quote_char {
                    let quoted = quote_value(value, q, escape_char);
                    self.out.write_all(quoted.as_bytes()).map_err(CsvError::Io)?;
                } else {
                    self.out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
                }
            }
            QuoteMode::AllNonNull => {
                // Quote non-null (value is non-null here)
                if let Some(q) = quote_char {
                    let quoted = quote_value(value, q, escape_char);
                    self.out.write_all(quoted.as_bytes()).map_err(CsvError::Io)?;
                } else {
                    // No quote char: escape
                    let esc = escape_char.unwrap_or('\\');
                    let escaped = escape_value(value, esc, &delimiter, quote_char);
                    self.out.write_all(escaped.as_bytes()).map_err(CsvError::Io)?;
                }
            }
            QuoteMode::NonNumeric => {
                // In Java, NON_NUMERIC quotes values that are not instances of Number.
                // Since all CSV values are strings (not numeric Java types), always quote.
                if let Some(q) = quote_char {
                    let quoted = quote_value(value, q, escape_char);
                    self.out.write_all(quoted.as_bytes()).map_err(CsvError::Io)?;
                } else {
                    self.out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
                }
            }
            QuoteMode::Minimal => {
                // Quote only when needed
                if let Some(q) = quote_char {
                    if needs_quoting(value, &delimiter, q, escape_char,
                                     self.format.get_comment_marker(),
                                     self.new_record) {
                        let quoted = quote_value(value, q, escape_char);
                        self.out.write_all(quoted.as_bytes()).map_err(CsvError::Io)?;
                    } else {
                        self.out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
                    }
                } else {
                    // No quote char: just write (or escape)
                    if let Some(esc) = escape_char {
                        let escaped = escape_value(value, esc, &delimiter, quote_char);
                        self.out.write_all(escaped.as_bytes()).map_err(CsvError::Io)?;
                    } else {
                        self.out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Print a comment line.
    pub fn print_comment(&mut self, comment: &str) -> Result<()> {
        let marker = match self.format.get_comment_marker() {
            Some(m) => m,
            None => return Ok(()), // no-op if comments disabled
        };
        // Split on CR, LF, CRLF
        let lines = split_lines(comment);
        for line in &lines {
            write!(self.out, "{} {}", marker, line).map_err(CsvError::Io)?;
            self.print_record_separator()?;
        }
        self.new_record = true;
        Ok(())
    }

    /// Print a record terminator.
    pub fn println(&mut self) -> Result<()> {
        if self.format.trailing_delimiter {
            let delim = self.format.get_delimiter().to_string();
            self.out.write_all(delim.as_bytes()).map_err(CsvError::Io)?;
        }
        self.print_record_separator()?;
        self.record_count += 1;
        self.new_record = true;
        Ok(())
    }

    fn print_record_separator(&mut self) -> Result<()> {
        let sep = self.format.get_record_separator()
            .unwrap_or("\r\n")
            .to_string();
        self.out.write_all(sep.as_bytes()).map_err(CsvError::Io)?;
        Ok(())
    }

    /// Print a full record.
    pub fn print_record(&mut self, values: &[&str]) -> Result<()> {
        for v in values {
            self.print(v)?;
        }
        self.println()?;
        Ok(())
    }

    /// Print a full record with optional null values.
    pub fn print_record_opts(&mut self, values: &[Option<&str>]) -> Result<()> {
        for v in values {
            self.print_opt(*v)?;
        }
        self.println()?;
        Ok(())
    }

    /// Flush the underlying writer.
    pub fn flush(&mut self) -> Result<()> {
        self.out.flush().map_err(CsvError::Io)
    }

    /// Return the number of records printed.
    pub fn record_count(&self) -> u64 {
        self.record_count
    }

    /// Return a reference to the underlying writer.
    pub fn out(&self) -> &W {
        &self.out
    }

    /// Close the printer.
    pub fn close(mut self) -> Result<()> {
        if self.format.get_auto_flush() {
            self.flush()?;
        }
        Ok(())
    }
}

fn needs_quoting(
    value: &str,
    delimiter: &str,
    quote: char,
    escape: Option<char>,
    comment_marker: Option<char>,
    _new_record: bool,
) -> bool {
    if value.is_empty() {
        return false;
    }
    // Contains delimiter
    if value.contains(delimiter) {
        return true;
    }
    // Contains quote char
    if value.contains(quote) {
        return true;
    }
    // Contains escape char
    if let Some(esc) = escape {
        if value.contains(esc) {
            return true;
        }
    }
    // Contains CR or LF
    if value.contains('\r') || value.contains('\n') {
        return true;
    }
    // Starts with comment marker
    if let Some(cm) = comment_marker {
        if value.starts_with(cm) {
            return true;
        }
    }
    // Leading or trailing space/control chars
    let first = value.chars().next().unwrap();
    let last = value.chars().last().unwrap();
    if first == ' ' || first == '\t' || first < ' ' {
        return true;
    }
    if last == ' ' || last == '\t' {
        return true;
    }
    false
}

fn quote_value(value: &str, quote: char, escape: Option<char>) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push(quote);
    for ch in value.chars() {
        if ch == quote {
            if let Some(esc) = escape {
                if esc != quote {
                    out.push(esc);
                    out.push(ch);
                    continue;
                }
            }
            // Double quote
            out.push(quote);
            out.push(ch);
        } else if Some(ch) == escape {
            out.push(ch);
            out.push(ch);
        } else {
            out.push(ch);
        }
    }
    out.push(quote);
    out
}

fn escape_value(value: &str, escape: char, delimiter: &str, _quote: Option<char>) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        let ch_str = ch.to_string();
        if ch == escape || ch_str == delimiter || ch == '\n' || ch == '\r' {
            out.push(escape);
        }
        out.push(ch);
    }
    out
}

fn is_numeric_value(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    value.parse::<f64>().is_ok() || value.parse::<i64>().is_ok()
}

fn split_lines(s: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let mut start = 0;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            result.push(&s[start..i]);
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1;
            }
            i += 1;
            start = i;
        } else if bytes[i] == b'\n' {
            result.push(&s[start..i]);
            i += 1;
            start = i;
        } else {
            i += 1;
        }
    }
    if start < s.len() {
        result.push(&s[start..]);
    } else if result.is_empty() {
        result.push("");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CsvFormat;
    use crate::quote_mode::QuoteMode;

    // --- Helper ---

    fn print_records(fmt: CsvFormat, records: &[&[&str]]) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, fmt).expect("printer init failed");
        for rec in records {
            printer.print_record(rec).expect("print_record failed");
        }
        drop(printer);
        buf
    }

    fn print_opt_records(fmt: CsvFormat, records: &[&[Option<&str>]]) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, fmt).expect("printer init failed");
        for rec in records {
            printer.print_record_opts(rec).expect("print_record_opts failed");
        }
        drop(printer);
        buf
    }

    // --- Printer tests (parity against Java ref captured via ref.sh) ---

    /// Simple record with default format (comma delimiter, CRLF).
    /// ref.sh: echo -n '[["a","b","c"]]' | ref.sh print
    /// → a,b,c\r\n
    #[test]
    fn test_simple_record() {
        let fmt = CsvFormat::default_format();
        let out = print_records(fmt, &[&["a", "b", "c"]]);
        assert_eq!(out, b"a,b,c\r\n");
    }

    /// Field containing a comma must be quoted.
    /// ref.sh: echo -n '[["a,b","c"]]' | ref.sh print
    /// → "a,b",c\r\n
    #[test]
    fn test_field_with_comma_is_quoted() {
        let fmt = CsvFormat::default_format();
        let out = print_records(fmt, &[&["a,b", "c"]]);
        assert_eq!(out, b"\"a,b\",c\r\n");
    }

    /// Field containing a double-quote: the quote is doubled.
    /// ref.sh: echo -n '[["a\"b","c"]]' | ref.sh print
    /// → "a""b",c\r\n
    #[test]
    fn test_field_with_embedded_quote() {
        let fmt = CsvFormat::default_format();
        let out = print_records(fmt, &[&["a\"b", "c"]]);
        assert_eq!(out, b"\"a\"\"b\",c\r\n");
    }

    /// QuoteMode ALL: every field is quoted.
    /// ref.sh: echo -n '[["a","b"]]' | ref.sh print --quote-mode ALL
    /// → "a","b"\r\n
    #[test]
    fn test_quote_mode_all() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_quote_mode(Some(QuoteMode::All))
            .build()
            .unwrap();
        let out = print_records(fmt, &[&["a", "b"]]);
        assert_eq!(out, b"\"a\",\"b\"\r\n");
    }

    /// QuoteMode NONE with escape char: special chars are escaped, not quoted.
    /// ref.sh: echo -n '[["a,b","c"]]' | ref.sh print --quote-mode NONE --escape '\\'
    /// → a\,b,c\r\n
    #[test]
    fn test_quote_mode_none_with_escape() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_quote(None)
            .set_escape(Some('\\'))
            .set_quote_mode(Some(QuoteMode::None_))
            .build()
            .unwrap();
        let out = print_records(fmt, &[&["a,b", "c"]]);
        assert_eq!(out, b"a\\,b,c\r\n");
    }

    /// Null value printed as null_string (unquoted).
    /// ref.sh: echo -n '[[null,"b"]]' | ref.sh print --null-string 'NULL'
    /// → NULL,b\r\n
    #[test]
    fn test_null_to_null_string() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_null_string(Some("NULL".to_string()))
            .build()
            .unwrap();
        let out = print_opt_records(fmt, &[&[None, Some("b")]]);
        assert_eq!(out, b"NULL,b\r\n");
    }

    /// Trailing delimiter appended before record separator.
    /// ref.sh: echo -n '[["a","b"]]' | ref.sh print --trailing-delimiter
    /// → a,b,\r\n
    #[test]
    fn test_trailing_delimiter() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_trailing_delimiter(true)
            .build()
            .unwrap();
        let out = print_records(fmt, &[&["a", "b"]]);
        assert_eq!(out, b"a,b,\r\n");
    }

    /// QuoteMode NON_NUMERIC: all string values (not numeric Java types) are quoted.
    /// ref.sh: echo -n '[["a","42"]]' | ref.sh print --quote-mode NON_NUMERIC
    /// → "a","42"\r\n  (Java treats all CSV strings as non-numeric)
    #[test]
    fn test_quote_mode_non_numeric() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_quote_mode(Some(QuoteMode::NonNumeric))
            .build()
            .unwrap();
        let out = print_records(fmt, &[&["a", "42"]]);
        assert_eq!(out, b"\"a\",\"42\"\r\n");
    }

    /// QuoteMode ALL_NON_NULL: non-null values are quoted; null values use null_string (unquoted).
    /// ref.sh: echo -n '[["a",null]]' | ref.sh print --quote-mode ALL_NON_NULL --null-string 'NULL'
    /// → "a",NULL\r\n
    #[test]
    fn test_quote_mode_all_non_null() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .set_null_string(Some("NULL".to_string()))
            .build()
            .unwrap();
        let out = print_opt_records(fmt, &[&[Some("a"), None]]);
        assert_eq!(out, b"\"a\",NULL\r\n");
    }

    /// MYSQL format: tab delimiter, LF record separator, backslash escape, no quote char.
    /// ref.sh: echo -n '[["a\tb","c\nd"]]' | ref.sh print --format MYSQL
    /// → a\<TAB>b<TAB>c\<LF>d<LF>  (od: a\\\tb\tc\nd\n)
    #[test]
    fn test_mysql_escape_behavior() {
        let fmt = CsvFormat::mysql();
        let out = print_records(fmt, &[&["a\tb", "c\nd"]]);
        // MYSQL: tab delimiter, escape=\, no quote. \t in value → \<tab>, \n → \<lf>
        // The escape char is backslash, delimiter is tab.
        // "a\tb" contains a tab (= delimiter), so it becomes "a\\\tb"
        // "c\nd" contains \n (line break), so it becomes "c\\\nd"
        // Record separator is LF.
        // Full output: a\<TAB>b<TAB>c\<LF>d<LF>
        assert_eq!(out, b"a\\\tb\tc\\\nd\n");
    }

    /// POSTGRESQL_CSV format: comma delimiter, LF record separator, double-quote, AllNonNull mode.
    /// ref.sh: echo -n '[["a\"b","c"]]' | ref.sh print --format POSTGRESQL_CSV
    /// → "a""b","c"\n
    #[test]
    fn test_postgresql_csv() {
        let fmt = CsvFormat::postgresql_csv();
        let out = print_records(fmt, &[&["a\"b", "c"]]);
        assert_eq!(out, b"\"a\"\"b\",\"c\"\n");
    }

    /// Field with embedded CR+LF: must be quoted (Minimal mode triggers quoting).
    /// ref.sh: echo -n $'[["a\\r\\nb"]]' | ref.sh print
    /// → "a\r\nb"\r\n
    #[test]
    fn test_field_with_crlf() {
        let fmt = CsvFormat::default_format();
        let out = print_records(fmt, &[&["a\r\nb"]]);
        assert_eq!(out, b"\"a\r\nb\"\r\n");
    }

    /// print_comment writes comment marker + space + text + record separator.
    /// When format has comment_marker='#', print_comment("hello") → "# hello\r\n"
    #[test]
    fn test_print_comment() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_comment_marker(Some('#'))
            .build()
            .unwrap();
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        printer.print_comment("hello").unwrap();
        drop(printer);
        assert_eq!(buf, b"# hello\r\n");
    }

    /// print_comment with multi-line text splits on LF.
    #[test]
    fn test_print_comment_multiline() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_comment_marker(Some('#'))
            .build()
            .unwrap();
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        printer.print_comment("line1\nline2").unwrap();
        drop(printer);
        assert_eq!(buf, b"# line1\r\n# line2\r\n");
    }

    /// LF record separator (not CRLF).
    #[test]
    fn test_lf_record_separator() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_record_separator(Some("\n".to_string()))
            .build()
            .unwrap();
        let out = print_records(fmt, &[&["a", "b"]]);
        assert_eq!(out, b"a,b\n");
    }

    /// record_count increments with each printed record.
    #[test]
    fn test_record_count() {
        let fmt = CsvFormat::default_format();
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        assert_eq!(printer.record_count(), 0);
        printer.print_record(&["a"]).unwrap();
        assert_eq!(printer.record_count(), 1);
        printer.print_record(&["b"]).unwrap();
        assert_eq!(printer.record_count(), 2);
    }
}
