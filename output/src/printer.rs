// Port of CSVPrinter.java

use std::fmt;

use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::quote_mode::QuoteMode;
use crate::constants;

/// Prints values in a CSV format.
///
/// Generic over any sink that implements `fmt::Write`.
pub struct CsvPrinter<W: fmt::Write> {
    out: W,
    format: CsvFormat,
    new_record: bool,
    record_count: u64,
}

impl<W: fmt::Write> CsvPrinter<W> {
    /// Creates a new CsvPrinter wrapping the given sink with the given format.
    ///
    /// Validates the format, then prints any header comments and header record.
    pub fn new(out: W, format: CsvFormat) -> Result<Self, CsvError> {
        format.validate()?;
        let mut printer = CsvPrinter {
            out,
            format,
            new_record: true,
            record_count: 0,
        };

        // Print header comments if any
        if let Some(comments) = printer.format.get_header_comments() {
            for c in &comments {
                printer.print_comment(c)?;
            }
        }

        // Print header record if set and not skipped
        if let Some(headers) = printer.format.get_header() {
            if !printer.format.get_skip_header_record() {
                let strs: Vec<Option<String>> = headers.clone();
                for opt_s in &strs {
                    printer.print_opt(opt_s.as_deref())?;
                }
                printer.end_of_record()?;
            }
        }

        Ok(printer)
    }

    /// Returns a reference to the underlying sink.
    pub fn get_out(&self) -> &W {
        &self.out
    }

    /// Returns the number of records printed (not including comments or headers).
    pub fn record_count(&self) -> u64 {
        self.record_count
    }

    /// Writes the record separator (and trailing delimiter if configured).
    pub fn println(&mut self) -> Result<(), CsvError> {
        self.format
            .println(&mut self.out)
            .map_err(|e| CsvError::Csv(e.to_string()))?;
        self.new_record = true;
        Ok(())
    }

    /// Core value emitter. Prepends the delimiter if not the first value on the line,
    /// then writes `char_seq` directly (no further quoting — used for null values and
    /// pre-formatted strings).
    fn emit_raw(&mut self, char_seq: &str) -> Result<(), CsvError> {
        if !self.new_record {
            let delim = self.format.get_delimiter_string().to_string();
            self.out
                .write_str(&delim)
                .map_err(|e| CsvError::Csv(e.to_string()))?;
        }
        self.new_record = false;
        self.out
            .write_str(char_seq)
            .map_err(|e| CsvError::Csv(e.to_string()))?;
        Ok(())
    }

    /// Prints an optional value. `None` → null_string (possibly quoted for ALL mode).
    ///
    /// Matches Java `CSVFormat.print(Object, Appendable, boolean)`.
    pub fn print_opt(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        let was_new_record = self.new_record;
        match value {
            None => {
                // Null: emit null representation directly (no quoting by the value pipeline)
                // Java: if null_string==null → ""; if ALL → quotedNullString; else → nullString
                let null_repr: String = match self.format.get_null_string() {
                    None => constants::EMPTY.to_string(),
                    Some(ns) => {
                        if self.format.get_quote_mode() == Some(QuoteMode::All) {
                            // Replicate quotedNullString: quoteChar + nullString + quoteChar
                            let qc = self.format.get_quote_character().unwrap_or('"');
                            format!("{}{}{}", qc, ns, qc)
                        } else {
                            ns.to_string()
                        }
                    }
                };
                self.emit_raw(&null_repr)?;
            }
            Some(s) => {
                // Non-null: apply trim, then quote/escape via format
                let trimmed: &str = if self.format.get_trim() { s.trim() } else { s };
                // Prepend delimiter if needed (before building buf so we can pass was_new_record)
                if !self.new_record {
                    let delim = self.format.get_delimiter_string().to_string();
                    self.out
                        .write_str(&delim)
                        .map_err(|e| CsvError::Csv(e.to_string()))?;
                }
                self.new_record = false;
                let mut buf = String::new();
                self.format.print_value(trimmed, &mut buf, was_new_record);
                self.out
                    .write_str(&buf)
                    .map_err(|e| CsvError::Csv(e.to_string()))?;
            }
        }
        Ok(())
    }

    /// Prints a non-null string value (convenience wrapper over print_opt).
    pub fn print(&mut self, value: &str) -> Result<(), CsvError> {
        self.print_opt(Some(value))
    }

    /// Prints a comment on a new line.
    ///
    /// If the format has no comment marker, this is a no-op.
    /// The comment is split on CR, LF, and CRLF; each line is prefixed with
    /// `<comment_marker> ` (comment marker + space).
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        // Ensure we start on a new line
        if !self.new_record {
            self.println()?;
        }
        let cm = self.format.get_comment_marker().unwrap();
        self.out
            .write_char(cm)
            .map_err(|e| CsvError::Csv(e.to_string()))?;
        self.out
            .write_char(constants::SP)
            .map_err(|e| CsvError::Csv(e.to_string()))?;

        let chars: Vec<char> = comment.chars().collect();
        let len = chars.len();
        let mut i = 0;
        while i < len {
            let c = chars[i];
            match c {
                '\r' => {
                    // CRLF or just CR
                    if i + 1 < len && chars[i + 1] == '\n' {
                        i += 1; // consume the LF of CRLF
                    }
                    self.println()?;
                    self.out
                        .write_char(cm)
                        .map_err(|e| CsvError::Csv(e.to_string()))?;
                    self.out
                        .write_char(constants::SP)
                        .map_err(|e| CsvError::Csv(e.to_string()))?;
                }
                '\n' => {
                    self.println()?;
                    self.out
                        .write_char(cm)
                        .map_err(|e| CsvError::Csv(e.to_string()))?;
                    self.out
                        .write_char(constants::SP)
                        .map_err(|e| CsvError::Csv(e.to_string()))?;
                }
                _ => {
                    self.out
                        .write_char(c)
                        .map_err(|e| CsvError::Csv(e.to_string()))?;
                }
            }
            i += 1;
        }
        self.println()?;
        Ok(())
    }

    /// Prints the given values as a single record followed by the record separator.
    pub fn print_record(&mut self, values: &[&str]) -> Result<(), CsvError> {
        for v in values {
            self.print(v)?;
        }
        self.end_of_record()
    }

    /// Prints the given optional values as a single record followed by the record separator.
    pub fn print_record_opt(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        for v in values {
            self.print_opt(*v)?;
        }
        self.end_of_record()
    }

    /// Prints multiple records.
    pub fn print_records(&mut self, records: &[&[&str]]) -> Result<(), CsvError> {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    /// Prints multiple optional records.
    pub fn print_records_opt(&mut self, records: &[&[Option<&str>]]) -> Result<(), CsvError> {
        for record in records {
            self.print_record_opt(record)?;
        }
        Ok(())
    }

    /// Flush — no-op for fmt::Write sinks.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        Ok(())
    }

    /// Prints the record separator and increments the record count.
    fn end_of_record(&mut self) -> Result<(), CsvError> {
        self.println()?;
        self.record_count += 1;
        Ok(())
    }
}

/// Convenience constructor for a printer that writes to a `String`.
impl CsvPrinter<String> {
    /// Creates a new printer that writes to an internal String buffer.
    pub fn to_string_writer(format: CsvFormat) -> Result<Self, CsvError> {
        CsvPrinter::new(String::new(), format)
    }

    /// Returns the accumulated output as a String, consuming the printer.
    pub fn into_string(self) -> String {
        self.out
    }
}
