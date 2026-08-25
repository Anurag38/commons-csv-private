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
                // Quote non-numeric values
                let is_numeric = is_numeric_value(value);
                if !is_numeric {
                    if let Some(q) = quote_char {
                        let quoted = quote_value(value, q, escape_char);
                        self.out.write_all(quoted.as_bytes()).map_err(CsvError::Io)?;
                    } else {
                        self.out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
                    }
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
