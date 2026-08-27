use std::io::Write;
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::quote_mode::QuoteMode;

/// CSV printer — analog of Java's CSVPrinter.
pub struct CsvPrinter<W: Write> {
    writer: W,
    format: CsvFormat,
    /// Whether the current record is new (no fields printed yet).
    new_record: bool,
    record_count: u64,
}

impl<W: Write> CsvPrinter<W> {
    /// Creates a new CsvPrinter writing to the given writer with the given format.
    /// Emits header comments and header record on construction, as the Java reference does.
    pub fn new(mut writer: W, format: CsvFormat) -> Result<Self, CsvError> {
        let mut printer = CsvPrinter {
            writer,
            format,
            new_record: true,
            record_count: 0,
        };
        // Emit header comments
        let header_comments: Vec<String> = printer.format.get_header_comments().to_vec();
        for comment in &header_comments {
            printer.print_comment(comment)?;
        }
        // Emit header record
        if printer.format.get_header().is_some() && !printer.format.get_skip_header_record() {
            let headers: Vec<String> = printer.format.get_header().unwrap().to_vec();
            for h in &headers {
                printer.print_str(Some(h.as_str()))?;
            }
            printer.println_no_count()?;
        }
        Ok(printer)
    }

    /// Returns a reference to the format used by this printer.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    /// Returns the record count (does not include comments or headers).
    pub fn get_record_count(&self) -> u64 {
        self.record_count
    }

    /// Prints a single optional string field value.
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        self.print_str(value)
    }

    fn print_str(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        // Resolve null — produce an owned String to avoid lifetime issues
        let char_seq: String = match value {
            None => {
                match (self.format.get_null_string(), self.format.get_quote_mode()) {
                    (Some(_), Some(QuoteMode::All)) => {
                        self.format.get_quoted_null_string()
                            .map(|s| s.to_string())
                            .unwrap_or_default()
                    }
                    (Some(ns), _) => ns.to_string(),
                    (None, _) => String::new(),
                }
            }
            Some(s) => {
                if self.format.get_trim() {
                    s.trim().to_string()
                } else {
                    s.to_string()
                }
            }
        };

        // Write delimiter if not first field
        if !self.new_record {
            let delim = self.format.get_delimiter().to_string();
            self.writer.write_all(delim.as_bytes()).map_err(CsvError::Io)?;
        }

        // Determine how to write the value
        let is_null = value.is_none();
        let has_null_string = self.format.get_null_string().is_some();
        let has_quote = self.format.get_quote_character().is_some();
        let has_escape = self.format.get_escape_character().is_some();
        let new_rec = self.new_record;

        let quote_mode = self.format.get_quote_mode().unwrap_or(QuoteMode::Minimal);
        if is_null && !has_null_string {
            // Empty, no quoting needed
        } else if is_null && quote_mode != QuoteMode::All {
            // Null with a nullString: write raw unquoted (AllNonNull, Minimal, NonNumeric, None)
            self.writer.write_all(char_seq.as_bytes()).map_err(CsvError::Io)?;
        } else if has_quote {
            self.print_with_quotes(&char_seq.clone(), new_rec)?;
        } else if has_escape {
            self.print_with_escapes(&char_seq.clone())?;
        } else {
            self.writer.write_all(char_seq.as_bytes()).map_err(CsvError::Io)?;
        }

        self.new_record = false;
        Ok(())
    }

    fn print_with_escapes(&mut self, s: &str) -> Result<(), CsvError> {
        let escape = self.format.get_escape_character().unwrap();
        let delim: Vec<char> = self.format.get_delimiter().chars().collect();
        let delim_len = delim.len();
        let quote_set = self.format.get_quote_character().is_some();
        let quote_char = self.format.get_quote_character().unwrap_or('\0');
        let comment_set = self.format.get_comment_marker().is_some();
        let comment_char = self.format.get_comment_marker().unwrap_or('\0');

        let chars: Vec<char> = s.chars().collect();
        let len = chars.len();
        let mut start = 0;
        let mut pos = 0;

        while pos < len {
            let c = chars[pos];
            let is_delimiter_start = self.is_delimiter(c, &chars, pos, &delim);
            let is_cr = c == '\r';
            let is_lf = c == '\n';
            let is_comment = comment_set && pos == 0 && c == comment_char;

            if is_cr || is_lf || c == escape || (quote_set && c == quote_char) || is_delimiter_start || is_comment {
                // flush segment before this char
                if pos > start {
                    let segment: String = chars[start..pos].iter().collect();
                    self.writer.write_all(segment.as_bytes()).map_err(CsvError::Io)?;
                }
                let escaped_char = if is_lf { 'n' } else if is_cr { 'r' } else { c };
                self.write_escape(escape, escaped_char)?;
                if is_delimiter_start {
                    for i in 1..delim_len {
                        pos += 1;
                        self.write_escape(escape, chars[pos])?;
                    }
                }
                start = pos + 1;
            }
            pos += 1;
        }

        if pos > start {
            let segment: String = chars[start..pos].iter().collect();
            self.writer.write_all(segment.as_bytes()).map_err(CsvError::Io)?;
        }
        Ok(())
    }

    fn write_escape(&mut self, escape: char, c: char) -> Result<(), CsvError> {
        let mut buf = [0u8; 4];
        let s = escape.encode_utf8(&mut buf);
        self.writer.write_all(s.as_bytes()).map_err(CsvError::Io)?;
        let s2 = c.encode_utf8(&mut buf);
        self.writer.write_all(s2.as_bytes()).map_err(CsvError::Io)?;
        Ok(())
    }

    fn is_delimiter(&self, c: char, chars: &[char], pos: usize, delim: &[char]) -> bool {
        if delim.is_empty() { return false; }
        if c != delim[0] { return false; }
        for (i, &dc) in delim.iter().enumerate() {
            if pos + i >= chars.len() || chars[pos + i] != dc {
                return false;
            }
        }
        true
    }

    fn print_with_quotes(&mut self, s: &str, new_record: bool) -> Result<(), CsvError> {
        let quote_char = self.format.get_quote_character().unwrap();
        let escape_char = if self.format.get_escape_character().is_some() {
            self.format.get_escape_character().unwrap()
        } else {
            quote_char
        };
        let delim: Vec<char> = self.format.get_delimiter().chars().collect();
        let delim_len = delim.len();
        let comment_set = self.format.get_comment_marker().is_some();
        let comment_char = self.format.get_comment_marker().unwrap_or('\0');

        let quote_mode = self.format.get_quote_mode().unwrap_or(QuoteMode::Minimal);
        let chars: Vec<char> = s.chars().collect();
        let len = chars.len();

        let mut do_quote = match quote_mode {
            QuoteMode::All | QuoteMode::AllNonNull => true,
            QuoteMode::NonNumeric => true, // We can't detect numeric from &str, always quote
            QuoteMode::None => {
                // Use escape mode
                self.print_with_escapes(s)?;
                return Ok(());
            }
            QuoteMode::Minimal => {
                // Determine if quoting is needed
                let mut needs_quote = false;
                if len == 0 {
                    if new_record {
                        needs_quote = true;
                    }
                } else {
                    let first = chars[0];
                    // Quote if leading char <= '#' (0x23) or is whitespace or is comment marker
                    if (first as u32) <= 0x23 || first.is_whitespace() || (comment_set && first == comment_char) {
                        needs_quote = true;
                    } else {
                        // Check all chars for special chars
                        let mut pos = 0;
                        while pos < len {
                            let c = chars[pos];
                            if c == '\n' || c == '\r' || c == quote_char || c == escape_char
                                || self.is_delimiter(c, &chars, pos, &delim)
                            {
                                needs_quote = true;
                                break;
                            }
                            pos += 1;
                        }
                        if !needs_quote {
                            // Check trailing char
                            let last = chars[len - 1];
                            if last <= ' ' || last.is_whitespace() {
                                needs_quote = true;
                            }
                        }
                    }
                }
                needs_quote
            }
        };

        if !do_quote {
            self.writer.write_all(s.as_bytes()).map_err(CsvError::Io)?;
            return Ok(());
        }

        // Write with encapsulation
        let mut buf = [0u8; 4];
        let qb = quote_char.encode_utf8(&mut buf);
        self.writer.write_all(qb.as_bytes()).map_err(CsvError::Io)?;

        let mut start = 0;
        let mut pos = 0;
        while pos < len {
            let c = chars[pos];
            if c == quote_char || c == escape_char {
                // flush up to here
                if pos > start {
                    let seg: String = chars[start..pos].iter().collect();
                    self.writer.write_all(seg.as_bytes()).map_err(CsvError::Io)?;
                }
                let eb = escape_char.encode_utf8(&mut buf);
                self.writer.write_all(eb.as_bytes()).map_err(CsvError::Io)?;
                start = pos; // include current char
            }
            pos += 1;
        }
        if pos > start {
            let seg: String = chars[start..pos].iter().collect();
            self.writer.write_all(seg.as_bytes()).map_err(CsvError::Io)?;
        }
        let qb2 = quote_char.encode_utf8(&mut buf);
        self.writer.write_all(qb2.as_bytes()).map_err(CsvError::Io)?;
        Ok(())
    }

    /// Ends the current record by writing the record separator.
    pub fn println(&mut self) -> Result<(), CsvError> {
        self.println_no_count()?;
        self.record_count += 1;
        Ok(())
    }

    fn println_no_count(&mut self) -> Result<(), CsvError> {
        if self.format.get_trailing_delimiter() {
            let delim = self.format.get_delimiter().to_string();
            self.writer.write_all(delim.as_bytes()).map_err(CsvError::Io)?;
        }
        if let Some(sep) = self.format.get_record_separator() {
            self.writer.write_all(sep.as_bytes()).map_err(CsvError::Io)?;
        }
        self.new_record = true;
        Ok(())
    }

    /// Prints a comment line.
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        if !self.format.is_commenting() {
            return Ok(());
        }
        if !self.new_record {
            self.println_no_count()?;
        }
        let cm = self.format.get_comment_marker().unwrap();
        let mut buf = [0u8; 4];
        let cmb = cm.encode_utf8(&mut buf);
        self.writer.write_all(cmb.as_bytes()).map_err(CsvError::Io)?;
        self.writer.write_all(b" ").map_err(CsvError::Io)?;

        let chars: Vec<char> = comment.chars().collect();
        let len = chars.len();
        let mut i = 0;
        while i < len {
            let c = chars[i];
            match c {
                '\r' => {
                    if i + 1 < len && chars[i + 1] == '\n' {
                        i += 1;
                    }
                    self.println_no_count()?;
                    let cmb = cm.encode_utf8(&mut buf);
                    self.writer.write_all(cmb.as_bytes()).map_err(CsvError::Io)?;
                    self.writer.write_all(b" ").map_err(CsvError::Io)?;
                }
                '\n' => {
                    self.println_no_count()?;
                    let cmb = cm.encode_utf8(&mut buf);
                    self.writer.write_all(cmb.as_bytes()).map_err(CsvError::Io)?;
                    self.writer.write_all(b" ").map_err(CsvError::Io)?;
                }
                _ => {
                    let cb = c.encode_utf8(&mut buf);
                    self.writer.write_all(cb.as_bytes()).map_err(CsvError::Io)?;
                }
            }
            i += 1;
        }
        self.println_no_count()?;
        Ok(())
    }

    /// Prints a numeric value without quoting (for NON_NUMERIC quote mode).
    /// Java's CSVPrinter treats `value instanceof Number` as numeric — never quoted.
    pub fn print_numeric(&mut self, value: &str) -> Result<(), CsvError> {
        if !self.new_record {
            let delim = self.format.get_delimiter().to_string();
            self.writer.write_all(delim.as_bytes()).map_err(CsvError::Io)?;
        }
        self.writer.write_all(value.as_bytes()).map_err(CsvError::Io)?;
        self.new_record = false;
        Ok(())
    }

    /// Prints all values in an iterable as a record (increments record count).
    pub fn print_record<'a, I>(&mut self, values: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = Option<&'a str>>,
    {
        for v in values {
            self.print(v)?;
        }
        self.println()
    }

    /// Prints multiple records.
    pub fn print_records<'a, I, R>(&mut self, records: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = R>,
        R: IntoIterator<Item = Option<&'a str>>,
    {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        self.writer.flush().map_err(CsvError::Io)
    }

    /// Closes the printer (flushes if auto_flush is set).
    pub fn close(mut self) -> Result<(), CsvError> {
        if self.format.get_auto_flush() {
            self.flush()?;
        }
        Ok(())
    }

    /// Closes the printer with explicit flush control.
    pub fn close_with_flush(mut self, flush: bool) -> Result<(), CsvError> {
        if flush || self.format.get_auto_flush() {
            self.flush()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CsvFormat;
    use crate::quote_mode::QuoteMode;

    fn fmt_default() -> CsvFormat {
        CsvFormat::default_format()
    }

    fn print_to_string(format: CsvFormat, values: &[Option<&str>]) -> String {
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, format).unwrap();
        for v in values {
            printer.print(*v).unwrap();
        }
        printer.println().unwrap();
        String::from_utf8(buf).unwrap()
    }

    // ---- QuoteMode::ALL ----
    #[test]
    fn test_quote_all() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::All))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("a"), Some("b"), Some("c")]);
        assert_eq!(result, "\"a\",\"b\",\"c\"\n");
    }

    // ---- QuoteMode::ALL_NON_NULL ----
    #[test]
    fn test_quote_all_non_null() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("a"), None, Some("c")]);
        assert_eq!(result, "\"a\",,\"c\"\n");
    }

    // ---- QuoteMode::MINIMAL — no special chars ----
    #[test]
    fn test_quote_minimal_plain() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("hello"), Some("world")]);
        assert_eq!(result, "hello,world\n");
    }

    // ---- QuoteMode::MINIMAL — contains delimiter ----
    #[test]
    fn test_quote_minimal_delimiter() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("a,b"), Some("c")]);
        assert_eq!(result, "\"a,b\",c\n");
    }

    // ---- PARITY FIX: QuoteMode::MINIMAL — escape char triggers quoting ----
    #[test]
    fn test_quote_minimal_escape_char_triggers_quoting() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_escape_character(Some('\\'))
            .set_record_separator(Some("\n".to_string()))
            .build();
        // Value contains the escape char — should be quoted
        let result = print_to_string(fmt, &[Some("a\\b")]);
        assert!(result.contains('"'), "Expected quoting when value contains escape char: {}", result);
    }

    // ---- PARITY FIX: QuoteMode::MINIMAL — empty field first on line ----
    #[test]
    fn test_quote_minimal_empty_first_field() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some(""), Some("a")]);
        // Empty field first on a line must be quoted
        assert!(result.starts_with("\"\""), "Expected quoted empty first field: {}", result);
    }

    // ---- PARITY FIX: QuoteMode::MINIMAL — leading char <= '#' (0x23) ----
    #[test]
    fn test_quote_minimal_leading_low_char() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_record_separator(Some("\n".to_string()))
            .build();
        // '#' is 0x23; '!' is 0x21 which is <= 0x23 so should be quoted
        let result = print_to_string(fmt, &[Some("!hello")]);
        assert!(result.starts_with('"'), "Expected quoting for leading low char: {}", result);
    }

    // ---- PARITY FIX: QuoteMode::MINIMAL — leading '#' (comment char default) ----
    #[test]
    fn test_quote_minimal_leading_hash_with_comment() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_comment_marker(Some('#'))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("#comment-like")]);
        assert!(result.starts_with('"'), "Expected quoting for leading comment char: {}", result);
    }

    // ---- PARITY FIX: QuoteMode::NONE — LF becomes escape+'n' ----
    #[test]
    fn test_none_mode_lf_escaped() {
        let fmt = CsvFormat::builder()
            .set_quote_character(None)
            .set_quote_mode(Some(QuoteMode::None))
            .set_escape_character(Some('\\'))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("a\nb")]);
        assert!(result.contains("\\n"), "LF should be escaped as \\n: {}", result);
        // The record separator adds a trailing \n, so strip it before checking
        let value_part = result.trim_end_matches('\n');
        assert!(!value_part.contains('\n'), "Should not contain raw LF in value: {}", result);
    }

    // ---- PARITY FIX: QuoteMode::NONE — CR becomes escape+'r' ----
    #[test]
    fn test_none_mode_cr_escaped() {
        let fmt = CsvFormat::builder()
            .set_quote_character(None)
            .set_quote_mode(Some(QuoteMode::None))
            .set_escape_character(Some('\\'))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("a\rb")]);
        assert!(result.contains("\\r"), "CR should be escaped as \\r: {}", result);
    }

    // ---- PARITY FIX: QuoteMode::NONE — delimiter escaped ----
    #[test]
    fn test_none_mode_delimiter_escaped() {
        let fmt = CsvFormat::builder()
            .set_quote_character(None)
            .set_quote_mode(Some(QuoteMode::None))
            .set_escape_character(Some('\\'))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("a,b")]);
        assert!(result.contains("\\,"), "Delimiter should be escaped: {}", result);
    }

    // ---- PARITY FIX: QuoteMode::NONE — quote char escaped when configured ----
    #[test]
    fn test_none_mode_quote_escaped() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::None))
            .set_escape_character(Some('\\'))
            .set_record_separator(Some("\n".to_string()))
            .build();
        // Default quote char is '"'
        let result = print_to_string(fmt, &[Some("say \"hi\"")]);
        assert!(result.contains("\\\""), "Quote char should be escaped: {}", result);
    }

    // ---- PARITY FIX: QuoteMode::NONE — comment marker escaped ----
    #[test]
    fn test_none_mode_comment_escaped() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::None))
            .set_escape_character(Some('\\'))
            .set_comment_marker(Some('#'))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("#start")]);
        assert!(result.starts_with("\\#"), "Leading comment char should be escaped: {}", result);
    }

    // ---- printComment ----
    #[test]
    fn test_print_comment() {
        let fmt = CsvFormat::builder()
            .set_comment_marker(Some('#'))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        printer.print_comment("hello world").unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert_eq!(s, "# hello world\n");
    }

    #[test]
    fn test_print_comment_multiline() {
        let fmt = CsvFormat::builder()
            .set_comment_marker(Some('#'))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        printer.print_comment("line1\nline2").unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert_eq!(s, "# line1\n# line2\n");
    }

    #[test]
    fn test_print_comment_disabled() {
        let fmt = CsvFormat::builder()
            .set_record_separator(Some("\n".to_string()))
            .build();
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        printer.print_comment("ignored").unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert_eq!(s, "");
    }

    // ---- null string ----
    #[test]
    fn test_null_string() {
        let fmt = CsvFormat::builder()
            .set_null_string(Some("NULL".to_string()))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[None, Some("a")]);
        assert_eq!(result, "NULL,a\n");
    }

    // ---- trailing delimiter ----
    #[test]
    fn test_trailing_delimiter() {
        let fmt = CsvFormat::builder()
            .set_trailing_delimiter(true)
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("a"), Some("b")]);
        assert_eq!(result, "a,b,\n");
    }

    // ---- record count ----
    #[test]
    fn test_record_count() {
        let fmt = CsvFormat::builder()
            .set_record_separator(Some("\n".to_string()))
            .build();
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        printer.print_record(vec![Some("a"), Some("b")]).unwrap();
        printer.print_record(vec![Some("c")]).unwrap();
        assert_eq!(printer.get_record_count(), 2);
    }

    // ---- header emission ----
    #[test]
    fn test_header_emission() {
        let fmt = CsvFormat::builder()
            .set_header(&["id", "name"])
            .set_record_separator(Some("\n".to_string()))
            .build();
        let mut buf = Vec::new();
        let _printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert_eq!(s, "id,name\n");
    }

    // ---- header comments emission ----
    #[test]
    fn test_header_comments_emission() {
        let fmt = CsvFormat::builder()
            .set_comment_marker(Some('#'))
            .set_header_comments(vec!["my comment".to_string()])
            .set_record_separator(Some("\n".to_string()))
            .build();
        let mut buf = Vec::new();
        let _printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert_eq!(s, "# my comment\n");
    }

    // ---- record separator ----
    #[test]
    fn test_crlf_record_separator() {
        let fmt = CsvFormat::builder()
            .set_record_separator(Some("\r\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("a")]);
        assert_eq!(result, "a\r\n");
    }

    // ---- quote doubling (no escape char, quote in value) ----
    #[test]
    fn test_quote_doubling() {
        let fmt = CsvFormat::builder()
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_quote_character(Some('"'))
            // No escape character — should double-quote
            .set_record_separator(Some("\n".to_string()))
            .build();
        let result = print_to_string(fmt, &[Some("say \"hi\"")]);
        // Should be "say ""hi"""
        assert_eq!(result, "\"say \"\"hi\"\"\"\n");
    }

    // ---- print_records ----
    #[test]
    fn test_print_records() {
        let fmt = CsvFormat::builder()
            .set_record_separator(Some("\n".to_string()))
            .build();
        let mut buf = Vec::new();
        let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        let records: Vec<Vec<Option<&str>>> = vec![
            vec![Some("a"), Some("b")],
            vec![Some("c"), Some("d")],
        ];
        printer.print_records(records).unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert_eq!(s, "a,b\nc,d\n");
    }
}
