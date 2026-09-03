use std::io::Write;
use crate::{CSVFormat, CsvError, QuoteMode};
use crate::constants::SP;

/// Prints CSV records to a `Write` target.
///
/// Faithful port of `org.apache.commons.csv.CSVPrinter`.
pub struct CSVPrinter<W: Write> {
    out: W,
    format: CSVFormat,
    new_record: bool,
}

impl<W: Write> CSVPrinter<W> {
    /// Creates a new printer writing to `out` with the given format.
    /// Prints header comments and header (if configured) immediately.
    pub fn new(out: W, format: CSVFormat) -> Result<Self, CsvError> {
        let mut printer = CSVPrinter { out, format, new_record: true };

        // Print header comments first
        if let Some(comments) = printer.format.header_comments().map(|c| c.to_vec()) {
            for line in &comments {
                printer.print_comment(line)?;
            }
        }

        // Print header record (if set and not skip_header_record)
        if !printer.format.skip_header_record() {
            if let Some(header) = printer.format.header().map(|h| h.to_vec()) {
                for col in &header {
                    printer.print(Some(col.as_str()))?;
                }
                printer.println()?;
            }
        }

        Ok(printer)
    }

    // ── core print logic ──────────────────────────────────────────────────────

    /// Internal: print a single optional value given the explicit new_record flag.
    /// Handles null logic (CSV-203), trim, quoting/escaping.
    fn print_with_new_record(&mut self, value: Option<&str>, new_record: bool) -> Result<(), CsvError> {
        if !new_record {
            self.out.write_all(&[self.format.delimiter() as u8])?;
        }

        match value {
            None => {
                // CSV-203 null handling: write as-is, no quoting applied
                let null_string = self.format.null_string();
                let to_write = match null_string {
                    None => "",
                    Some(ns) => ns,
                };
                // Apply trim to null string the same way as non-null values
                let trimmed_owned;
                let to_write = if self.format.trim() {
                    trimmed_owned = trim_java(to_write);
                    trimmed_owned.as_str()
                } else {
                    to_write
                };
                if self.format.quote_mode() == Some(QuoteMode::All) && null_string.is_some() {
                    // Pre-build quoted form and write it raw
                    let q = self.format.quote_character().unwrap_or('"');
                    let mut s = String::new();
                    s.push(q);
                    s.push_str(to_write);
                    s.push(q);
                    self.out.write_all(s.as_bytes())?;
                    return Ok(());
                }
                self.out.write_all(to_write.as_bytes())?;
            }
            Some(raw) => {
                // Apply trim if configured (matches Java trim() which trims whitespace <= SP)
                let trimmed: &str;
                let owned;
                if self.format.trim() {
                    owned = trim_java(raw);
                    trimmed = owned.as_str();
                } else {
                    trimmed = raw;
                }
                if self.format.is_quote_character_set() {
                    let mut buf = String::new();
                    print_and_quote(&self.format, &mut buf, trimmed, new_record);
                    self.out.write_all(buf.as_bytes())?;
                } else if self.format.is_escape_character_set() {
                    let mut buf = String::new();
                    print_and_escape(&self.format, &mut buf, trimmed);
                    self.out.write_all(buf.as_bytes())?;
                } else {
                    self.out.write_all(trimmed.as_bytes())?;
                }
            }
        }
        Ok(())
    }

    // ── public API ────────────────────────────────────────────────────────────

    /// Prints a single optional value (does not end the record).
    pub fn print(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        let nr = self.new_record;
        self.print_with_new_record(value, nr)?;
        self.new_record = false;
        if self.format.auto_flush() {
            self.out.flush()?;
        }
        Ok(())
    }

    /// Prints a non-null string value.
    pub fn print_value(&mut self, value: &str) -> Result<(), CsvError> {
        self.print(Some(value))
    }

    /// Outputs the record separator (trailing delimiter + record separator).
    pub fn println(&mut self) -> Result<(), CsvError> {
        if self.format.trailing_delimiter() {
            self.out.write_all(&[self.format.delimiter() as u8])?;
        }
        if let Some(sep) = self.format.record_separator() {
            self.out.write_all(sep.as_bytes())?;
        }
        self.new_record = true;
        if self.format.auto_flush() {
            self.out.flush()?;
        }
        Ok(())
    }

    /// Prints a comment on a new line. No-op if comment marker is not set.
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        let marker = self.format.comment_marker().unwrap();
        if !self.new_record {
            self.println()?;
        }
        write!(self.out, "{}{}", marker, SP)?;
        let chars: Vec<char> = comment.chars().collect();
        let len = chars.len();
        let mut i = 0usize;
        while i < len {
            let c = chars[i];
            match c {
                '\r' => {
                    // skip LF following CR
                    if i + 1 < len && chars[i + 1] == '\n' {
                        i += 1;
                    }
                    self.println()?;
                    write!(self.out, "{}{}", marker, SP)?;
                }
                '\n' => {
                    self.println()?;
                    write!(self.out, "{}{}", marker, SP)?;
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

    /// Prints a complete record from an iterable of optional string values.
    pub fn print_record_opt<'a, I>(&mut self, values: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = Option<&'a str>>,
    {
        for value in values {
            self.print(value)?;
        }
        self.println()?;
        Ok(())
    }

    /// Prints a complete record from a slice of `&str`.
    pub fn print_record(&mut self, values: &[&str]) -> Result<(), CsvError> {
        for &v in values {
            self.print(Some(v))?;
        }
        self.println()?;
        Ok(())
    }

    /// Prints multiple records from an iterator of `&[&str]`.
    pub fn print_records<'a, I>(&mut self, records: I) -> Result<(), CsvError>
    where
        I: IntoIterator<Item = &'a [&'a str]>,
    {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        self.out.flush()?;
        Ok(())
    }

    /// Closes by flushing if auto_flush is set, then drops the writer.
    pub fn close(mut self) -> Result<(), CsvError> {
        if self.format.auto_flush() {
            self.out.flush()?;
        }
        Ok(())
    }

    /// Returns a reference to the underlying writer.
    pub fn get_out(&self) -> &W {
        &self.out
    }
}

// ── quoting/escaping helpers ──────────────────────────────────────────────────

/// Port of CSVFormat.printAndEscape — escapes CR/LF/delimiter/escape using the escape char.
fn print_and_escape(fmt: &CSVFormat, out: &mut String, value: &str) {
    let esc = fmt.escape_character().unwrap();
    let delim = fmt.delimiter();
    let mut start = 0usize;
    let chars: Vec<char> = value.chars().collect();
    let len = chars.len();
    out.reserve(len * 2);
    let mut pos = 0usize;
    while pos < len {
        let c = chars[pos];
        if c == '\r' || c == '\n' || c == delim || c == esc {
            // flush segment before
            for &ch in &chars[start..pos] {
                out.push(ch);
            }
            out.push(esc);
            if c == '\n' {
                out.push('n');
            } else if c == '\r' {
                out.push('r');
            } else {
                out.push(c);
            }
            start = pos + 1;
        }
        pos += 1;
    }
    for &ch in &chars[start..pos] {
        out.push(ch);
    }
}

/// Port of CSVFormat.printAndQuote — decides whether to quote and does it.
fn print_and_quote(fmt: &CSVFormat, out: &mut String, value: &str, new_record: bool) {
    let quote_char = fmt.quote_character().unwrap();
    let delim = fmt.delimiter();
    let chars: Vec<char> = value.chars().collect();
    let len = chars.len();

    let quote_mode = fmt.quote_mode().unwrap_or(QuoteMode::Minimal);

    // Determine whether to quote and the starting scan position
    let (quote, scan_start) = match quote_mode {
        QuoteMode::All | QuoteMode::AllNonNull => (true, 0usize),
        QuoteMode::NonNumeric => (true, 0usize), // all &str are non-numeric
        QuoteMode::None => {
            // use escape mode instead
            print_and_escape(fmt, out, value);
            return;
        }
        QuoteMode::Minimal => {
            if len == 0 {
                // always quote empty first token on the line
                if new_record { (true, 0usize) } else { (false, 0usize) }
            } else {
                let first = chars[0];
                if (first as u32) <= ('#' as u32) {
                    // start <= '#' (COMMENT), quote
                    (true, 0usize)
                } else {
                    // scan for special chars
                    let mut need = false;
                    let mut scan_pos = 0usize;
                    let mut p = 0usize;
                    while p < len {
                        let c = chars[p];
                        if c == '\n' || c == '\r' || c == quote_char || c == delim {
                            need = true;
                            scan_pos = p;
                            break;
                        }
                        p += 1;
                    }
                    if !need && len > 0 {
                        let last = *chars.last().unwrap();
                        if (last as u32) <= (SP as u32) {
                            need = true;
                        }
                    }
                    if need {
                        (true, scan_pos)
                    } else {
                        // no quoting needed — write raw
                        out.push_str(value);
                        return;
                    }
                }
            }
        }
    };

    if !quote {
        out.push_str(value);
        return;
    }

    // Write quoted value: scan from scan_start, double any internal quote chars
    out.push(quote_char);
    let mut start = 0usize;
    let mut pos = scan_start;
    while pos < len {
        let c = chars[pos];
        if c == quote_char {
            // write value[start..pos+1] (includes the quote char), then set start=pos
            // so the quote char is written again on the next segment (doubling it)
            let seg: String = chars[start..pos + 1].iter().collect();
            out.push_str(&seg);
            start = pos; // re-write this quote char next segment
        }
        pos += 1;
    }
    // write remaining segment
    let seg: String = chars[start..len].iter().collect();
    out.push_str(&seg);
    out.push(quote_char);
}

/// Trims leading and trailing characters with code point <= SP (ASCII 0x20).
/// Mirrors Java `CharSequenceUtils.trim` / `String.trim()`.
fn trim_java(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut start = 0usize;
    while start < bytes.len() && bytes[start] <= b' ' {
        start += 1;
    }
    let mut end = bytes.len();
    while end > start && bytes[end - 1] <= b' ' {
        end -= 1;
    }
    s[start..end].to_string()
}
