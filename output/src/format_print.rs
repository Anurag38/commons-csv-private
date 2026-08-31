use std::io;
use crate::constants;
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::quote_mode::QuoteMode;

/// Print/quote/escape methods on CsvFormat (mirrors CSVFormat.java L2206-2605).
impl CsvFormat {
    // ─── Public API ──────────────────────────────────────────────────────────

    /// Formats values as a single CSV record string (strips trailing recordSeparator).
    pub fn format(&self, values: &[Option<&str>]) -> Result<String, CsvError> {
        let mut out: Vec<u8> = Vec::new();
        self.print_record(&mut out, values)?;
        let s = String::from_utf8(out)
            .map_err(|e| CsvError::Io(io::Error::new(io::ErrorKind::InvalidData, e)))?;
        let len = if let Some(rs) = &self.record_separator {
            if s.ends_with(rs.as_str()) {
                s.len() - rs.len()
            } else {
                s.len()
            }
        } else {
            s.len()
        };
        Ok(s[..len].to_string())
    }

    /// Prints `value` to `out`. Trims if `getTrim()`. `new_record` = first value of record.
    pub fn print(
        &self,
        value: Option<&str>,
        out: &mut dyn io::Write,
        new_record: bool,
    ) -> Result<(), CsvError> {
        // Determine the char sequence and whether the "object" is null
        let (is_null_object, char_seq): (bool, &str);
        match value {
            None => {
                is_null_object = true;
                char_seq = if self.null_string.is_none() {
                    constants::EMPTY
                } else if self.quote_mode == Some(QuoteMode::All) {
                    // quotedNullString is written raw (already pre-quoted)
                    self.quoted_null_string.as_deref().unwrap_or(constants::EMPTY)
                } else {
                    self.null_string.as_deref().unwrap_or(constants::EMPTY)
                };
            }
            Some(s) => {
                is_null_object = false;
                char_seq = s;
            }
        }

        // Trim if needed
        let char_seq = if self.trim {
            char_seq.trim_matches(|c: char| c <= ' ')
        } else {
            char_seq
        };

        self.do_print(is_null_object, char_seq, out, new_record)
    }

    /// Writes the trailing delimiter (if set) and the record separator (if set).
    pub fn println(&self, out: &mut dyn io::Write) -> Result<(), CsvError> {
        if self.trailing_delimiter {
            out.write_all(self.delimiter.as_bytes()).map_err(CsvError::Io)?;
        }
        if let Some(rs) = &self.record_separator {
            out.write_all(rs.as_bytes()).map_err(CsvError::Io)?;
        }
        Ok(())
    }

    /// Prints all `values` as a single record followed by the record separator.
    pub fn print_record(
        &self,
        out: &mut dyn io::Write,
        values: &[Option<&str>],
    ) -> Result<(), CsvError> {
        for (i, value) in values.iter().enumerate() {
            self.print(*value, out, i == 0)?;
        }
        self.println(out)?;
        Ok(())
    }

    /// Prints a comment line if comment marker is set.
    pub fn print_comment(&self, comment: &str, out: &mut dyn io::Write) -> Result<(), CsvError> {
        if let Some(marker) = self.comment_marker {
            write!(out, "{} {}", marker, comment).map_err(CsvError::Io)?;
            self.println(out)?;
        }
        Ok(())
    }

    /// Quotes/escapes `value` and writes it to `out` (public, newRecord=false implied).
    pub(crate) fn print_with_quotes(
        &self,
        value: Option<&str>,
        out: &mut dyn io::Write,
    ) -> Result<(), CsvError> {
        let s = value.unwrap_or(constants::EMPTY);
        self.print_with_quotes_nr(s, out, false)
    }

    /// Escapes `value` (no quoting) and writes it to `out`.
    pub(crate) fn print_with_escape(
        &self,
        value: Option<&str>,
        out: &mut dyn io::Write,
    ) -> Result<(), CsvError> {
        let char_seq = value.unwrap_or(constants::EMPTY);
        let escape = self.escape_character.unwrap_or('\\');
        let quote_set = self.quote_character.is_some();
        let quote = self.quote_character.unwrap_or('\0');
        let comment_marker_set = self.comment_marker.is_some();
        let comment_char = self.comment_marker.unwrap_or('\0');
        let delim: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim.len();

        let char_indices: Vec<(usize, char)> = char_seq.char_indices().collect();
        let total_chars = char_indices.len();
        let mut start_byte = 0usize;
        let mut i = 0usize;

        while i < total_chars {
            let (byte_pos, c) = char_indices[i];
            let is_delimiter_start = is_delimiter(c, char_seq, i, &delim, delim_len);
            let is_cr = c == constants::CR;
            let is_lf = c == constants::LF;
            let is_comment = comment_marker_set && i == 0 && c == comment_char;

            if is_cr || is_lf || c == escape || (quote_set && c == quote) || is_delimiter_start || is_comment {
                // write segment up to this position
                if byte_pos > start_byte {
                    out.write_all(&char_seq.as_bytes()[start_byte..byte_pos]).map_err(CsvError::Io)?;
                }
                // choose escaped char
                let escaped_c = if is_lf { 'n' } else if is_cr { 'r' } else { c };
                write_escape(escape, escaped_c, out)?;

                if is_delimiter_start {
                    for j in 1..delim_len {
                        i += 1;
                        if i < total_chars {
                            let (_, dc) = char_indices[i];
                            write_escape(escape, dc, out)?;
                        }
                        let _ = j;
                    }
                }

                // start_byte = start of next char
                start_byte = if i + 1 < total_chars {
                    char_indices[i + 1].0
                } else {
                    char_seq.len()
                };
            }
            i += 1;
        }

        // write last segment
        if start_byte < char_seq.len() {
            out.write_all(&char_seq.as_bytes()[start_byte..]).map_err(CsvError::Io)?;
        }
        Ok(())
    }

    // ─── Internal helpers ────────────────────────────────────────────────────

    /// Core of print(): writes delimiter prefix then value with quoting/escaping.
    fn do_print(
        &self,
        is_null: bool,
        value: &str,
        out: &mut dyn io::Write,
        new_record: bool,
    ) -> Result<(), CsvError> {
        if !new_record {
            out.write_all(self.delimiter.as_bytes()).map_err(CsvError::Io)?;
        }
        if is_null {
            // null object: write raw (null string / quotedNullString already determined by caller)
            out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
        } else if self.quote_character.is_some() {
            self.print_with_quotes_nr(value, out, new_record)?;
        } else if self.escape_character.is_some() {
            self.print_with_escape(Some(value), out)?;
        } else {
            out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
        }
        Ok(())
    }

    /// Full printWithQuotes with new_record for MINIMAL empty-token logic.
    pub(crate) fn print_with_quotes_nr(
        &self,
        value: &str,
        out: &mut dyn io::Write,
        new_record: bool,
    ) -> Result<(), CsvError> {
        let quote_char = self.quote_character.unwrap_or(constants::DOUBLE_QUOTE_CHAR);
        let escape_char = self.escape_character.unwrap_or(quote_char);
        let quote_mode = self.quote_mode.unwrap_or(QuoteMode::Minimal);
        let delim: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim.len();
        let chars: Vec<char> = value.chars().collect();
        let char_len = chars.len();

        let do_quote: bool;

        match quote_mode {
            QuoteMode::All | QuoteMode::AllNonNull => {
                do_quote = true;
            }
            QuoteMode::NonNumeric => {
                // All values are strings in our API -> treat as non-numeric -> always quote
                do_quote = true;
            }
            QuoteMode::None => {
                self.print_with_escape(Some(value), out)?;
                return Ok(());
            }
            QuoteMode::Minimal => {
                if char_len == 0 {
                    if new_record {
                        // empty first token must be quoted
                        return write_quoted(value, quote_char, escape_char, out);
                    } else {
                        // empty non-first: write nothing (raw empty string)
                        return Ok(());
                    }
                }
                let c0 = chars[0];
                if (c0 as u32) <= (constants::COMMENT as u32)
                    || c0.is_whitespace()
                    || self.comment_marker.map_or(false, |cm| c0 == cm)
                {
                    return write_quoted(value, quote_char, escape_char, out);
                }
                // Scan for LF/CR/quote/escape/delimiter
                let mut found_special = false;
                let mut scan_pos = 0usize;
                while scan_pos < char_len {
                    let c = chars[scan_pos];
                    if c == constants::LF
                        || c == constants::CR
                        || c == quote_char
                        || c == escape_char
                        || is_delimiter(c, value, scan_pos, &delim, delim_len)
                    {
                        found_special = true;
                        break;
                    }
                    scan_pos += 1;
                }
                if !found_special {
                    let last = chars[char_len - 1];
                    if (last as u32) <= (constants::SP as u32)
                        || last.is_whitespace()
                        || ends_with_delimiter_prefix(value, &delim, delim_len)
                    {
                        found_special = true;
                    }
                }
                if !found_special {
                    out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
                    return Ok(());
                }
                do_quote = true;
            }
        }

        if !do_quote {
            out.write_all(value.as_bytes()).map_err(CsvError::Io)?;
            return Ok(());
        }

        write_quoted(value, quote_char, escape_char, out)
    }
}

// ─── Free functions ────────────────────────────────────────────────────────────

/// Writes escape_char followed by c to out.
#[inline]
fn write_escape(escape: char, c: char, out: &mut dyn io::Write) -> Result<(), CsvError> {
    let mut buf = [0u8; 4];
    let s = escape.encode_utf8(&mut buf);
    out.write_all(s.as_bytes()).map_err(CsvError::Io)?;
    let s2 = c.encode_utf8(&mut buf);
    out.write_all(s2.as_bytes()).map_err(CsvError::Io)?;
    Ok(())
}

/// Writes quoted content: opening quote, content with escape doubling, closing quote.
fn write_quoted(value: &str, quote_char: char, escape_char: char, out: &mut dyn io::Write) -> Result<(), CsvError> {
    let mut buf = [0u8; 4];
    let qs = quote_char.encode_utf8(&mut buf);
    out.write_all(qs.as_bytes()).map_err(CsvError::Io)?;

    let mut byte_start = 0usize;
    for (byte_pos, c) in value.char_indices() {
        if c == quote_char || c == escape_char {
            out.write_all(&value.as_bytes()[byte_start..byte_pos]).map_err(CsvError::Io)?;
            let es = escape_char.encode_utf8(&mut buf);
            out.write_all(es.as_bytes()).map_err(CsvError::Io)?;
            byte_start = byte_pos; // the matched char itself is written next
        }
    }
    out.write_all(&value.as_bytes()[byte_start..]).map_err(CsvError::Io)?;

    let qs2 = quote_char.encode_utf8(&mut buf);
    out.write_all(qs2.as_bytes()).map_err(CsvError::Io)?;
    Ok(())
}

/// Returns true if ch0 at char index `start_char_idx` begins a full delimiter match in char_seq.
fn is_delimiter(ch0: char, char_seq: &str, start_char_idx: usize, delim: &[char], delim_len: usize) -> bool {
    if delim_len == 0 || ch0 != delim[0] {
        return false;
    }
    if delim_len == 1 {
        return true;
    }
    let chars: Vec<char> = char_seq.chars().collect();
    let total = chars.len();
    if start_char_idx + delim_len > total {
        return false;
    }
    for i in 1..delim_len {
        if chars[start_char_idx + i] != delim[i] {
            return false;
        }
    }
    true
}

/// Returns true if char_seq ends with a non-empty prefix of delimiter.
fn ends_with_delimiter_prefix(char_seq: &str, delim: &[char], delim_len: usize) -> bool {
    if delim_len < 2 {
        return false;
    }
    let chars: Vec<char> = char_seq.chars().collect();
    let len = chars.len();
    if len == 0 {
        return false;
    }
    let start_range = if len >= delim_len { len - delim_len + 1 } else { 0 };
    for start in start_range..len {
        let mut matched = true;
        for j in 0..delim_len {
            let idx = start + j;
            let c = if idx < len { chars[idx] } else { delim[idx - len] };
            if c != delim[j] {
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
