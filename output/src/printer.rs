// Port of CSVPrinter.java

use std::io::Write;
use crate::format::CSVFormat;
use crate::quote_mode::QuoteMode;
use crate::{CsvError, Result};

const CR: char = '\r';
const LF: char = '\n';
const SP: char = ' ';
/// '#' has ASCII value 35; COMMENT threshold used in MINIMAL quoting
const COMMENT: char = '#';

/// Prints CSV records according to a CSVFormat.
pub struct CSVPrinter<W: Write> {
    pub(crate) out: W,
    pub(crate) format: CSVFormat,
    pub(crate) new_record: bool,
}

impl<W: Write> CSVPrinter<W> {
    /// Creates a new CSVPrinter writing to `out` with the given format.
    /// Emits any headerComments and header declared in the format.
    pub fn new(mut out: W, format: CSVFormat) -> Result<Self> {
        let mut printer = CSVPrinter {
            out,
            format,
            new_record: true,
        };

        // emit header comments
        if let Some(comments) = printer.format.get_header_comments().map(|s| s.to_vec()) {
            for comment in &comments {
                printer.print_comment(comment)?;
            }
        }

        // emit header row
        let emit_header = printer.format.get_header().is_some()
            && !printer.format.get_skip_header_record();
        if emit_header {
            let header: Vec<String> = printer
                .format
                .get_header()
                .unwrap()
                .iter()
                .cloned()
                .collect();
            printer.print_record_strings(&header)?;
        }

        Ok(printer)
    }

    // ---- core print helpers ----

    /// Print a value that we know is non-null (a real string value).
    pub fn print(&mut self, value: &str) -> Result<()> {
        self.print_value(Some(value))
    }

    /// Print a null value — distinct code path so nullString substitution applies.
    pub fn print_null(&mut self) -> Result<()> {
        self.print_value(None)
    }

    /// Core dispatch: None = null, Some(s) = string value.
    pub fn print_value(&mut self, value: Option<&str>) -> Result<()> {
        // delimiter between fields
        if !self.new_record {
            write!(self.out, "{}", self.format.delimiter)?;
        }

        match value {
            None => {
                // null handling: emit nullString or empty
                let null_str = self.format.null_string.clone();
                let quote_mode = self.format.quote_mode;
                if let Some(ns) = null_str {
                    if quote_mode == Some(QuoteMode::All) {
                        let qc = self.format.quote_character.unwrap_or('"');
                        write!(self.out, "{}{}{}", qc, ns, qc)?;
                    } else {
                        write!(self.out, "{}", ns)?;
                    }
                }
                // else: nullString is None -> emit nothing (empty field)
            }
            Some(s) => {
                // trim if needed
                let trimmed;
                let s = if self.format.trim {
                    trimmed = s.trim().to_string();
                    trimmed.as_str()
                } else {
                    s
                };

                let new_record = self.new_record;
                if self.format.quote_character.is_some() {
                    self.print_and_quote(s, new_record, /* is_number */ false)?;
                } else if self.format.escape_character.is_some() {
                    self.print_and_escape(s)?;
                } else {
                    write!(self.out, "{}", s)?;
                }
            }
        }

        self.new_record = false;
        Ok(())
    }

    /// Print a numeric value — respects NON_NUMERIC quoting (numeric values are not quoted).
    pub fn print_numeric(&mut self, value: &str) -> Result<()> {
        // delimiter between fields
        if !self.new_record {
            write!(self.out, "{}", self.format.delimiter)?;
        }
        let new_record = self.new_record;
        if self.format.quote_character.is_some() {
            self.print_and_quote(value, new_record, /* is_number */ true)?;
        } else if self.format.escape_character.is_some() {
            self.print_and_escape(value)?;
        } else {
            write!(self.out, "{}", value)?;
        }
        self.new_record = false;
        Ok(())
    }

    fn print_and_escape(&mut self, value: &str) -> Result<()> {
        let escape = self.format.escape_character
            .ok_or_else(|| CsvError::Print("No escape character is set in the format".to_string()))?;
        let delim = self.format.delimiter;

        let mut start = 0usize;
        let chars: Vec<char> = value.chars().collect();
        let n = chars.len();
        let mut i = 0;
        while i < n {
            let c = chars[i];
            if c == CR || c == LF || c == delim || c == escape {
                // write segment before
                let seg: String = chars[start..i].iter().collect();
                write!(self.out, "{}", seg)?;
                let escaped = if c == LF { 'n' } else if c == CR { 'r' } else { c };
                write!(self.out, "{}{}", escape, escaped)?;
                start = i + 1;
            }
            i += 1;
        }
        // write remainder
        let seg: String = chars[start..n].iter().collect();
        write!(self.out, "{}", seg)?;
        Ok(())
    }

    fn print_and_quote(&mut self, value: &str, new_record: bool, is_number: bool) -> Result<()> {
        let delim = self.format.delimiter;
        let quote_char = self.format.quote_character.unwrap();
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();

        let mode = self.format.quote_mode.unwrap_or(QuoteMode::Minimal);

        let quote = match mode {
            QuoteMode::All | QuoteMode::AllNonNull => true,
            QuoteMode::NonNumeric => !is_number,
            QuoteMode::None => {
                // use escape path
                self.print_and_escape(value)?;
                return Ok(());
            }
            QuoteMode::Minimal => {
                if len == 0 {
                    new_record // quote empty only if first on line
                } else {
                    let first = chars[0];
                    if (first as u32) <= (COMMENT as u32) {
                        true
                    } else {
                        let mut q = false;
                        for &c in &chars {
                            if c == LF || c == CR || c == quote_char || c == delim {
                                q = true;
                                break;
                            }
                        }
                        if !q {
                            let last = chars[len - 1];
                            if (last as u32) <= (SP as u32) {
                                q = true;
                            }
                        }
                        q
                    }
                }
            }
        };

        if !quote {
            // write raw
            write!(self.out, "{}", value)?;
            return Ok(());
        }

        // write opening quote
        write!(self.out, "{}", quote_char)?;

        // write content with doubled quote chars
        let mut start = 0usize;
        let mut pos = 0usize;
        while pos < len {
            let c = chars[pos];
            if c == quote_char {
                // write chunk including this char (double it)
                let seg: String = chars[start..pos + 1].iter().collect();
                write!(self.out, "{}", seg)?;
                // set start to pos so this char is written again
                start = pos;
            }
            pos += 1;
        }
        // write last segment
        let seg: String = chars[start..pos].iter().collect();
        write!(self.out, "{}", seg)?;
        write!(self.out, "{}", quote_char)?;
        Ok(())
    }

    /// Prints a comment line.
    pub fn print_comment(&mut self, comment: &str) -> Result<()> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        if !self.new_record {
            self.println()?;
        }
        let marker = self.format.comment_marker.unwrap();
        write!(self.out, "{} ", marker)?;

        let chars: Vec<char> = comment.chars().collect();
        let n = chars.len();
        let mut i = 0;
        while i < n {
            let c = chars[i];
            match c {
                CR => {
                    if i + 1 < n && chars[i + 1] == LF {
                        i += 1;
                    }
                    self.println()?;
                    write!(self.out, "{} ", marker)?;
                }
                LF => {
                    self.println()?;
                    write!(self.out, "{} ", marker)?;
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

    /// Ends the current record by printing the record separator.
    pub fn println(&mut self) -> Result<()> {
        if self.format.trailing_delimiter {
            write!(self.out, "{}", self.format.delimiter)?;
        }
        if let Some(sep) = &self.format.record_separator.clone() {
            write!(self.out, "{}", sep)?;
        }
        self.new_record = true;
        Ok(())
    }

    /// Prints all values in a record, followed by the record separator.
    pub fn print_record(&mut self, values: &[&str]) -> Result<()> {
        for v in values {
            self.print(v)?;
        }
        self.println()?;
        Ok(())
    }

    fn print_record_strings(&mut self, values: &[String]) -> Result<()> {
        for v in values {
            self.print(v)?;
        }
        self.println()?;
        Ok(())
    }

    /// Print records from an iterable of string slices.
    pub fn print_records<'a, I>(&mut self, records: I) -> Result<()>
    where
        I: IntoIterator<Item = &'a [&'a str]>,
    {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<()> {
        self.out.flush()?;
        Ok(())
    }

    /// Closes the underlying writer (flushing first if auto_flush is set).
    pub fn close(mut self) -> Result<()> {
        if self.format.auto_flush {
            self.out.flush()?;
        }
        Ok(())
    }

    /// Returns a reference to the underlying writer.
    pub fn get_out(&self) -> &W {
        &self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CSVFormat;
    use crate::quote_mode::QuoteMode;

    fn print_to_string(format: CSVFormat, values: &[Option<&str>]) -> String {
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, format).unwrap();
        for v in values {
            match v {
                Some(s) => printer.print(s).unwrap(),
                None => printer.print_null().unwrap(),
            }
        }
        printer.println().unwrap();
        String::from_utf8(buf).unwrap()
    }

    fn record_to_string(format: CSVFormat, values: &[&str]) -> String {
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, format).unwrap();
        printer.print_record(values).unwrap();
        String::from_utf8(buf).unwrap()
    }

    // --- MINIMAL quoting ---

    #[test]
    fn test_minimal_no_quote_needed() {
        let fmt = CSVFormat::default_format();
        let result = record_to_string(fmt, &["hello", "world"]);
        assert_eq!(result, "hello,world\r\n");
    }

    #[test]
    fn test_minimal_quote_for_comma() {
        let fmt = CSVFormat::default_format();
        let result = record_to_string(fmt, &["hel,lo", "world"]);
        assert_eq!(result, "\"hel,lo\",world\r\n");
    }

    #[test]
    fn test_minimal_quote_for_newline() {
        let fmt = CSVFormat::default_format();
        let result = record_to_string(fmt, &["hel\nlo"]);
        assert_eq!(result, "\"hel\nlo\"\r\n");
    }

    #[test]
    fn test_minimal_doubled_quote() {
        let fmt = CSVFormat::default_format();
        let result = record_to_string(fmt, &["hel\"lo"]);
        assert_eq!(result, "\"hel\"\"lo\"\r\n");
    }

    #[test]
    fn test_minimal_empty_first_field_quoted() {
        let fmt = CSVFormat::default_format();
        let result = record_to_string(fmt, &[""]);
        assert_eq!(result, "\"\"\r\n");
    }

    #[test]
    fn test_minimal_empty_non_first_not_quoted() {
        let fmt = CSVFormat::default_format();
        let result = record_to_string(fmt, &["a", ""]);
        assert_eq!(result, "a,\r\n");
    }

    // --- ALL quoting ---

    #[test]
    fn test_all_quoting() {
        let fmt = CSVFormat::default_format().with_quote_mode(Some(QuoteMode::All));
        let result = record_to_string(fmt, &["a", "b"]);
        assert_eq!(result, "\"a\",\"b\"\r\n");
    }

    #[test]
    fn test_all_null_with_null_string() {
        let fmt = CSVFormat::default_format()
            .with_quote_mode(Some(QuoteMode::All))
            .with_null_string(Some("NULL".to_string()));
        let result = print_to_string(fmt, &[None]);
        assert_eq!(result, "\"NULL\"\r\n");
    }

    // --- ALL_NON_NULL quoting ---

    #[test]
    fn test_all_non_null_quoting() {
        let fmt = CSVFormat::default_format().with_quote_mode(Some(QuoteMode::AllNonNull));
        let result = record_to_string(fmt, &["a", "b"]);
        assert_eq!(result, "\"a\",\"b\"\r\n");
    }

    // --- NON_NUMERIC quoting ---

    #[test]
    fn test_non_numeric_quotes_string() {
        let fmt = CSVFormat::default_format().with_quote_mode(Some(QuoteMode::NonNumeric));
        let result = record_to_string(fmt, &["hello"]);
        assert_eq!(result, "\"hello\"\r\n");
    }

    #[test]
    fn test_non_numeric_does_not_quote_number() {
        let fmt = CSVFormat::default_format().with_quote_mode(Some(QuoteMode::NonNumeric));
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, fmt).unwrap();
        printer.print_numeric("42").unwrap();
        printer.println().unwrap();
        let result = String::from_utf8(buf).unwrap();
        assert_eq!(result, "42\r\n");
    }

    // --- NONE quoting (escape mode) ---

    #[test]
    fn test_none_escape_delimiter() {
        let fmt = CSVFormat::default_format()
            .with_quote(None)
            .with_quote_mode(Some(QuoteMode::None))
            .with_escape(Some('\\'));
        let result = record_to_string(fmt, &["hel,lo"]);
        assert_eq!(result, "hel\\,lo\r\n");
    }

    // --- null string ---

    #[test]
    fn test_null_string_substitution() {
        let fmt = CSVFormat::default_format().with_null_string(Some("\\N".to_string()));
        let result = print_to_string(fmt, &[None]);
        assert_eq!(result, "\\N\r\n");
    }

    #[test]
    fn test_print_empty_is_not_null() {
        let fmt = CSVFormat::default_format().with_null_string(Some("NULL".to_string()));
        // print("") should NOT substitute nullString; only print_null() should
        let result = print_to_string(fmt, &[Some("")]);
        // empty string first on record: MINIMAL -> quote it
        assert_eq!(result, "\"\"\r\n");
    }

    // --- trailing delimiter ---

    #[test]
    fn test_trailing_delimiter() {
        let fmt = CSVFormat::default_format().with_trailing_delimiter(true);
        let result = record_to_string(fmt, &["a", "b"]);
        assert_eq!(result, "a,b,\r\n");
    }

    // --- record separator ---

    #[test]
    fn test_record_separator_lf() {
        let fmt = CSVFormat::default_format().with_record_separator(Some("\n".to_string()));
        let result = record_to_string(fmt, &["a"]);
        assert_eq!(result, "a\n");
    }

    // --- comment ---

    #[test]
    fn test_comment() {
        let fmt = CSVFormat::default_format().with_comment_marker(Some('#'));
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, fmt).unwrap();
        printer.print_comment("hello world").unwrap();
        let result = String::from_utf8(buf).unwrap();
        assert_eq!(result, "# hello world\r\n");
    }

    #[test]
    fn test_comment_multiline() {
        let fmt = CSVFormat::default_format().with_comment_marker(Some('#'));
        let mut buf = Vec::new();
        let mut printer = CSVPrinter::new(&mut buf, fmt).unwrap();
        printer.print_comment("line1\nline2").unwrap();
        let result = String::from_utf8(buf).unwrap();
        assert_eq!(result, "# line1\r\n# line2\r\n");
    }

    // --- MINIMAL: first char <= '#' triggers quote ---

    #[test]
    fn test_minimal_low_ascii_first_char_quoted() {
        let fmt = CSVFormat::default_format();
        let result = record_to_string(fmt, &["!hello"]);
        assert_eq!(result, "\"!hello\"\r\n");
    }

    // --- MINIMAL: trailing space triggers quote ---

    #[test]
    fn test_minimal_trailing_space_quoted() {
        let fmt = CSVFormat::default_format();
        let result = record_to_string(fmt, &["hello "]);
        assert_eq!(result, "\"hello \"\r\n");
    }
}
