/// Port of CSVPrinter.java
use crate::constants::*;
use crate::error::CsvError;
use crate::format::CSVFormat;
use crate::quote_mode::QuoteMode;

/// CSVPrinter writes CSV records to an in-memory String sink using a given CSVFormat.
/// Mirrors Java CSVPrinter.java API.
pub struct CSVPrinter {
    pub(crate) format: CSVFormat,
    pub(crate) out: String,
    new_record: bool,
}

impl CSVPrinter {
    /// Create a new CSVPrinter. Eagerly writes header comments and header row per format.
    pub fn new(format: CSVFormat) -> Result<Self, CsvError> {
        let mut p = CSVPrinter {
            format,
            out: String::new(),
            new_record: true,
        };
        // Print header comments
        if let Some(comments) = p.format.get_header_comments() {
            for comment in comments {
                p.print_comment(&comment)?;
            }
        }
        // Print header row (if set and not skip_header_record)
        if let Some(header) = p.format.get_header() {
            if !header.is_empty() && !p.format.get_skip_header_record() {
                let vals: Vec<Option<&str>> = header.iter().map(|s| Some(s.as_str())).collect();
                p.print_record_internal(&vals)?;
            }
        }
        Ok(p)
    }

    /// Print a single value. None = Java null.
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        self.print_value(value, self.new_record);
        self.new_record = false;
        Ok(())
    }

    /// Print end of record (record separator).
    pub fn println(&mut self) -> Result<(), CsvError> {
        self.format.println(&mut self.out);
        self.new_record = true;
        Ok(())
    }

    /// Print a complete record (slice of optional values) followed by the record separator.
    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        self.print_record_internal(values)
    }

    fn print_record_internal(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        for (i, val) in values.iter().enumerate() {
            self.print_value(*val, i == 0);
        }
        self.format.println(&mut self.out);
        self.new_record = true;
        Ok(())
    }

    /// Print a comment line. No-op if comment marker is not set.
    /// Normalizes embedded CR/LF/CRLF to the record separator, prefixes each line with "# ".
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        let marker = self.format.get_comment_marker().unwrap();

        // If not at the start of a record, end the current line first
        if !self.new_record {
            self.format.println(&mut self.out);
            self.new_record = true;
        }

        // Emit the comment, normalizing CR/LF/CRLF to record separator
        self.out.push(marker);
        self.out.push(SP);

        let chars: Vec<char> = comment.chars().collect();
        let len = chars.len();
        let mut i = 0;
        while i < len {
            let c = chars[i];
            if c == CR {
                // CR or CRLF -> emit record_sep then restart line prefix
                if i + 1 < len && chars[i + 1] == LF {
                    i += 1; // skip LF
                }
                self.format.println(&mut self.out);
                self.out.push(marker);
                self.out.push(SP);
                // Reset new_record tracking (we're in the middle of a comment)
            } else if c == LF {
                self.format.println(&mut self.out);
                self.out.push(marker);
                self.out.push(SP);
            } else {
                self.out.push(c);
            }
            i += 1;
        }

        self.format.println(&mut self.out);
        self.new_record = true;
        Ok(())
    }

    /// Print multiple records. Each element is dispatched:
    ///   - &[Option<&str>] slice → record
    ///   - individual value → single-value record
    pub fn print_records(&mut self, records: &[Vec<Option<String>>]) -> Result<(), CsvError> {
        for record in records {
            let vals: Vec<Option<&str>> = record.iter().map(|v| v.as_deref()).collect();
            self.print_record_internal(&vals)?;
        }
        Ok(())
    }

    pub fn get_out(&self) -> &str {
        &self.out
    }

    pub fn flush(&mut self) -> Result<(), CsvError> {
        Ok(())
    }

    pub fn close(&mut self, flush: bool) -> Result<(), CsvError> {
        if flush {
            self.flush()?;
        }
        Ok(())
    }

    // ---- Internal print_value logic (mirrors CSVFormat.print() logic) ----

    fn print_value(&mut self, value: Option<&str>, new_record: bool) {
        if !new_record {
            self.out.push(self.format.delimiter);
        }

        // Handle null
        if value.is_none() {
            match self.format.null_string.as_deref() {
                None => {
                    // null with no null_string → empty (no quoting)
                    // Java: out.append(value) where value is the EMPTY constant
                    return;
                }
                Some(ns) => {
                    if self.format.quote_mode == Some(QuoteMode::ALL) {
                        if let Some(q) = self.format.quote_character {
                            self.out.push(q);
                            self.out.push_str(ns);
                            self.out.push(q);
                            return;
                        }
                    }
                    self.out.push_str(ns);
                    return;
                }
            }
        }

        let raw = value.unwrap();
        let trimmed_storage;
        let to_print: &str = if self.format.trim {
            trimmed_storage = raw.trim_matches(|c: char| c <= SP).to_string();
            &trimmed_storage
        } else {
            raw
        };

        if self.format.quote_character.is_some() {
            self.print_and_quote(to_print, new_record);
        } else if self.format.escape_character.is_some() {
            self.print_and_escape(to_print);
        } else {
            self.out.push_str(to_print);
        }
    }

    fn print_and_escape(&mut self, value: &str) {
        let delim = self.format.delimiter;
        let escape = self.format.escape_character.unwrap();
        let chars: Vec<char> = value.chars().collect();
        let mut start = 0usize;

        for (pos, &c) in chars.iter().enumerate() {
            if c == CR || c == LF || c == delim || c == escape {
                for i in start..pos {
                    self.out.push(chars[i]);
                }
                let mapped = if c == LF { 'n' } else if c == CR { 'r' } else { c };
                self.out.push(escape);
                self.out.push(mapped);
                start = pos + 1;
            }
        }
        for i in start..chars.len() {
            self.out.push(chars[i]);
        }
    }

    fn print_and_quote(&mut self, value: &str, new_record: bool) {
        let delim = self.format.delimiter;
        let quote_char = self.format.quote_character.unwrap();
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();

        let mode = self.format.quote_mode.unwrap_or(QuoteMode::MINIMAL);

        let do_quote = match mode {
            QuoteMode::ALL | QuoteMode::ALL_NON_NULL => true,
            QuoteMode::NON_NUMERIC => {
                // In the port, all values are strings (no numeric type), so always quote
                true
            }
            QuoteMode::NONE => {
                self.print_and_escape(value);
                return;
            }
            QuoteMode::MINIMAL => {
                if len == 0 {
                    new_record
                } else {
                    let first = chars[0];
                    if (first as u32) <= (COMMENT as u32) {
                        true
                    } else {
                        let has_special = chars.iter().any(|&c| c == LF || c == CR || c == quote_char || c == delim);
                        if has_special {
                            true
                        } else {
                            let last = *chars.last().unwrap();
                            (last as u32) <= (SP as u32)
                        }
                    }
                }
            }
        };

        if !do_quote {
            self.out.push_str(value);
            return;
        }

        // Encapsulate: wrap with quote_char, double any embedded quote_char
        self.out.push(quote_char);
        let mut start = 0usize;
        for pos in 0..len {
            if chars[pos] == quote_char {
                // write chars[start..=pos] (includes the quote_char once)
                for i in start..=pos {
                    self.out.push(chars[i]);
                }
                // start at pos so it gets written again (doubling)
                start = pos;
            }
        }
        for i in start..len {
            self.out.push(chars[i]);
        }
        self.out.push(quote_char);
    }
}
