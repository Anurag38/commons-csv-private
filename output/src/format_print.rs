use std::fmt::Write as FmtWrite;
use crate::format::CsvFormat;
use crate::enums::QuoteMode;
use crate::error::CsvError;
use crate::constants;

impl CsvFormat {
    /// Same test as Java String.trim(): ch <= ' '
    #[inline]
    pub(crate) fn is_trim_char(c: char) -> bool {
        c <= ' '
    }

    /// Java Character.isWhitespace for chars 0..=255 (NBSP 0xA0 is NOT whitespace).
    /// Whitespace: \t \n \x0B \x0C \r \x1C \x1D \x1E \x1F \x20
    #[inline]
    pub(crate) fn is_java_whitespace(c: char) -> bool {
        matches!(c, '\t' | '\n' | '\x0B' | '\x0C' | '\r' | '\x1C' | '\x1D' | '\x1E' | '\x1F' | ' ')
    }

    /// Check whether charSeq[pos..] starts with delimiter.
    fn is_delimiter_at(chars: &[char], pos: usize, delim: &[char]) -> bool {
        let dlen = delim.len();
        if dlen == 0 { return false; }
        if chars[pos] != delim[0] { return false; }
        if pos + dlen > chars.len() { return false; }
        for i in 1..dlen {
            if chars[pos + i] != delim[i] {
                return false;
            }
        }
        true
    }

    /// Check if value ends with a straddling prefix of the delimiter (multi-char delimiters only).
    fn ends_with_delimiter_prefix(chars: &[char], delim: &[char]) -> bool {
        let dlen = delim.len();
        if dlen < 2 {
            return false;
        }
        let len = chars.len();
        // Java: for (int start = Math.max(0, len - delimiterLength + 1); start < len; start++)
        let start_from = if len > dlen - 1 { len - dlen + 1 } else { 0 };
        for s in start_from..len {
            let mut matched = true;
            for j in 0..dlen {
                let idx = s + j;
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

    /// Trim: remove leading/trailing chars where ch <= ' '
    fn trim_value(value: &str) -> &str {
        let bytes = value.as_bytes();
        let mut start = 0;
        let mut end = bytes.len();
        while start < end && bytes[start] <= b' ' {
            start += 1;
        }
        while end > start && bytes[end - 1] <= b' ' {
            end -= 1;
        }
        &value[start..end]
    }

    fn write_str_err<W: FmtWrite>(out: &mut W, s: &str) -> Result<(), CsvError> {
        out.write_str(s).map_err(|e| CsvError::new(&e.to_string()))
    }

    fn write_char_err<W: FmtWrite>(out: &mut W, c: char) -> Result<(), CsvError> {
        out.write_char(c).map_err(|e| CsvError::new(&e.to_string()))
    }

    /// Print a single value to the appendable, with quoting/escaping applied.
    /// `new_record` = true means this is the first field in a record (no preceding delimiter).
    pub fn print_value<W: FmtWrite>(
        &self,
        value: &str,
        out: &mut W,
        new_record: bool,
    ) -> Result<(), CsvError> {
        // Prepend delimiter unless this is the first field
        if !new_record {
            Self::write_str_err(out, &self.delimiter)?;
        }
        // Apply trim if configured
        let value = if self.trim { Self::trim_value(value) } else { value };

        if self.quote_character.is_some() {
            self.print_with_quotes(value, out, new_record)
        } else if self.escape_character.is_some() {
            self.print_with_escapes(value, out)
        } else {
            Self::write_str_err(out, value)
        }
    }

    /// Print the record separator to the writer.
    pub fn print_record_separator<W: FmtWrite>(
        &self,
        out: &mut W,
    ) -> Result<(), CsvError> {
        if let Some(rs) = &self.record_separator {
            Self::write_str_err(out, rs)?;
        }
        Ok(())
    }

    /// printWithEscapes(charSeq, appendable): escape special chars using the escape character.
    /// Must only be called when escape_character is set.
    fn print_with_escapes<W: FmtWrite>(&self, value: &str, out: &mut W) -> Result<(), CsvError> {
        let chars: Vec<char> = value.chars().collect();
        let delim: Vec<char> = self.delimiter.chars().collect();
        let dlen = delim.len();
        let escape = self.escape_character.unwrap_or('\0');
        let quote_set = self.quote_character.is_some();
        let quote = self.quote_character.unwrap_or('\0');
        let comment_set = self.comment_marker.is_some();
        let comment = self.comment_marker.unwrap_or('\0');

        let end = chars.len();
        let mut start = 0usize;
        let mut pos = 0usize;

        while pos < end {
            let c = chars[pos];
            let is_delim_start = Self::is_delimiter_at(&chars, pos, &delim);
            let is_cr = c == '\r';
            let is_lf = c == '\n';
            // A leading comment marker would be read back as a comment, so escape it.
            let is_comment_start = comment_set && pos == 0 && c == comment;

            if is_cr || is_lf || c == escape || (quote_set && c == quote) || is_delim_start || is_comment_start {
                // write segment up until this char
                if pos > start {
                    for ch in &chars[start..pos] {
                        Self::write_char_err(out, *ch)?;
                    }
                }
                // escape: LF→'n', CR→'r', else the char itself
                let escaped = if is_lf { 'n' } else if is_cr { 'r' } else { c };
                Self::write_char_err(out, escape)?;
                Self::write_char_err(out, escaped)?;
                if is_delim_start {
                    for i in 1..dlen {
                        pos += 1;
                        Self::write_char_err(out, escape)?;
                        Self::write_char_err(out, chars[pos])?;
                    }
                }
                start = pos + 1;
            }
            pos += 1;
        }

        // write last segment
        if pos > start {
            for ch in &chars[start..pos] {
                Self::write_char_err(out, *ch)?;
            }
        }
        Ok(())
    }

    /// printWithQuotes(object, charSeq, out, newRecord): quote and escape the value.
    /// Must only be called when quote_character is set.
    fn print_with_quotes<W: FmtWrite>(&self, value: &str, out: &mut W, new_record: bool) -> Result<(), CsvError> {
        let chars: Vec<char> = value.chars().collect();
        let delim: Vec<char> = self.delimiter.chars().collect();
        let quote_char = self.quote_character.unwrap();
        // If escape char not specified, default to the quote char (quotes doubled)
        let escape_char = self.escape_character.unwrap_or(quote_char);
        let quote_mode = self.quote_mode.unwrap_or(QuoteMode::MINIMAL);
        let len = chars.len();
        let comment_set = self.comment_marker.is_some();
        let comment = self.comment_marker.unwrap_or('\0');

        let do_quote: bool;
        let mut scan_pos = 0usize;  // where the MINIMAL scan stopped (first char needing encap)

        match quote_mode {
            QuoteMode::ALL | QuoteMode::ALL_NON_NULL => {
                do_quote = true;
            }
            QuoteMode::NON_NUMERIC => {
                // Without object type info (we always have a string), treat as non-numeric → always quote
                do_quote = true;
            }
            QuoteMode::NONE => {
                return self.print_with_escapes(value, out);
            }
            QuoteMode::MINIMAL => {
                if len == 0 {
                    // Always quote empty token if it's first on the line
                    if new_record {
                        do_quote = true;
                    } else {
                        do_quote = false;
                    }
                } else {
                    let c = chars[0];
                    // c <= '#' (0x23=COMMENT) or whitespace or comment marker → quote
                    if c <= constants::COMMENT || Self::is_java_whitespace(c) || (comment_set && c == comment) {
                        do_quote = true;
                    } else {
                        let mut found = false;
                        let mut p = 0usize;
                        while p < len {
                            let c = chars[p];
                            if c == '\n' || c == '\r' || c == quote_char || c == escape_char
                                || Self::is_delimiter_at(&chars, p, &delim)
                            {
                                found = true;
                                scan_pos = p;
                                break;
                            }
                            p += 1;
                        }
                        if found {
                            do_quote = true;
                        } else {
                            // Check last char
                            let last = chars[len - 1];
                            if Self::is_trim_char(last) || Self::is_java_whitespace(last) {
                                do_quote = true;
                            } else if Self::ends_with_delimiter_prefix(&chars, &delim) {
                                do_quote = true;
                            } else {
                                do_quote = false;
                            }
                        }
                    }
                }
                if !do_quote {
                    for ch in &chars {
                        Self::write_char_err(out, *ch)?;
                    }
                    return Ok(());
                }
            }
        }

        if !do_quote {
            for ch in &chars {
                Self::write_char_err(out, *ch)?;
            }
            return Ok(());
        }

        // We need to quote: write opening quote, then content with escaping, then closing quote.
        // Per Java: pick up where scan_pos left off for MINIMAL (optimization), but for simplicity
        // we re-scan from 0 (correct behavior, just not the optimization from Java).
        let mut start = 0usize;
        let mut pos = 0usize;

        Self::write_char_err(out, quote_char)?;
        while pos < len {
            let c = chars[pos];
            if c == quote_char || c == escape_char {
                // write chunk up to here
                for ch in &chars[start..pos] {
                    Self::write_char_err(out, *ch)?;
                }
                Self::write_char_err(out, escape_char)?;
                start = pos; // restart WITH the matched char (write it as part of next segment)
            }
            pos += 1;
        }
        // write last segment
        for ch in &chars[start..pos] {
            Self::write_char_err(out, *ch)?;
        }
        Self::write_char_err(out, quote_char)?;
        Ok(())
    }

    /// Check whether a value needs quoting under MINIMAL mode.
    pub fn quote_value(&self, value: &str) -> bool {
        let chars: Vec<char> = value.chars().collect();
        let delim: Vec<char> = self.delimiter.chars().collect();
        let quote_char = self.quote_character.unwrap_or('"');
        let escape_char = self.escape_character.unwrap_or(quote_char);
        let comment_set = self.comment_marker.is_some();
        let comment = self.comment_marker.unwrap_or('\0');
        let len = chars.len();

        if len == 0 {
            return false;
        }
        let c = chars[0];
        if c <= constants::COMMENT || Self::is_java_whitespace(c) || (comment_set && c == comment) {
            return true;
        }
        for (pos, &c) in chars.iter().enumerate() {
            if c == '\n' || c == '\r' || c == quote_char || c == escape_char
                || Self::is_delimiter_at(&chars, pos, &delim)
            {
                return true;
            }
        }
        let last = chars[len - 1];
        if Self::is_trim_char(last) || Self::is_java_whitespace(last) {
            return true;
        }
        Self::ends_with_delimiter_prefix(&chars, &delim)
    }

    /// Determine whether a character needs escaping.
    pub fn needs_escape(&self, c: char) -> bool {
        let escape = match self.escape_character {
            Some(e) => e,
            None => return false,
        };
        let quote_set = self.quote_character.is_some();
        let quote = self.quote_character.unwrap_or('\0');
        let delim: Vec<char> = self.delimiter.chars().collect();
        c == '\r' || c == '\n' || c == escape || (quote_set && c == quote) || delim.contains(&c)
    }
}
