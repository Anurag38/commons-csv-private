//! Prints values in a [`CsvFormat`] CSV format.
//!
//! Ports `CSVPrinter` from Apache Commons CSV (Java) to Rust over any
//! [`std::io::Write`]. The value-formatting logic that lives on `CSVFormat` in
//! Java (`print`, `println`, `printWithQuotes`, `printWithEscapes`) is
//! implemented here as an `impl CsvFormat` block, because `csv_format.rs`
//! deliberately omits it to break the module dependency cycle.

use std::io::{self, Write};

use crate::constants;
use crate::csv_format::CsvFormat;
use crate::quote_mode::QuoteMode;

/// A value that can be printed by [`CsvPrinter`].
///
/// Mirrors the way Java's `CSVFormat.print(Object, ...)` treats its argument:
/// a `null` object, a character-sequence, or a `Number` (which affects
/// [`QuoteMode::NonNumeric`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CsvValue {
    /// A `null` value (Java `null`). Rendered via the format's null-string rules.
    Null,
    /// A textual value (Java `CharSequence`/`Object.toString()`).
    Text(String),
    /// A numeric value carrying its string rendering. Treated as a `Number` so
    /// [`QuoteMode::NonNumeric`] does not quote it.
    Number(String),
}

impl CsvValue {
    fn is_null(&self) -> bool {
        matches!(self, CsvValue::Null)
    }

    fn is_number(&self) -> bool {
        matches!(self, CsvValue::Number(_))
    }
}

impl From<&str> for CsvValue {
    fn from(s: &str) -> Self {
        CsvValue::Text(s.to_owned())
    }
}

impl From<String> for CsvValue {
    fn from(s: String) -> Self {
        CsvValue::Text(s)
    }
}

impl From<&String> for CsvValue {
    fn from(s: &String) -> Self {
        CsvValue::Text(s.clone())
    }
}

macro_rules! from_number {
    ($($t:ty),*) => {
        $(impl From<$t> for CsvValue {
            fn from(n: $t) -> Self {
                CsvValue::Number(n.to_string())
            }
        })*
    };
}
from_number!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);

impl<T> From<Option<T>> for CsvValue
where
    T: Into<CsvValue>,
{
    fn from(o: Option<T>) -> Self {
        match o {
            Some(v) => v.into(),
            None => CsvValue::Null,
        }
    }
}

// ---- Value-formatting logic ported from CSVFormat (Java) --------------------

impl CsvFormat {
    fn cf_is_quote_character_set(&self) -> bool {
        self.get_quote_character().is_some()
    }

    fn cf_is_escape_character_set(&self) -> bool {
        self.get_escape_character().is_some()
    }

    fn cf_escape<W: Write>(&self, c: char, out: &mut W) -> io::Result<()> {
        write!(out, "{}", self.get_escape_char())?;
        write!(out, "{}", c)
    }

    /// `String.trim()` semantics: strip chars <= SP from both ends.
    fn cf_trim(value: &str) -> &str {
        CsvFormat::trim_str(value)
    }

    /// Prints the value as the next field. Escaped/encapsulated as needed.
    ///
    /// Ports `CSVFormat.print(Object, Appendable, boolean)`.
    pub fn print_value<W: Write>(
        &self,
        value: &CsvValue,
        out: &mut W,
        new_record: bool,
    ) -> io::Result<()> {
        // Resolve the char sequence, matching Java's null handling.
        let char_sequence: String = match value {
            CsvValue::Null => {
                if self.get_null_string().is_none() {
                    String::new()
                } else if self.get_quote_mode() == Some(QuoteMode::All) {
                    self.get_quoted_null_string().unwrap_or("").to_owned()
                } else {
                    self.get_null_string().unwrap_or("").to_owned()
                }
            }
            CsvValue::Text(s) => s.clone(),
            CsvValue::Number(s) => s.clone(),
        };

        let char_sequence = if self.get_trim() {
            CsvFormat::cf_trim(&char_sequence).to_owned()
        } else {
            char_sequence
        };

        self.cf_print_inner(value, &char_sequence, out, new_record)
    }

    // Ports the private CSVFormat.print(object, value, out, newRecord).
    fn cf_print_inner<W: Write>(
        &self,
        object: &CsvValue,
        value: &str,
        out: &mut W,
        new_record: bool,
    ) -> io::Result<()> {
        if !new_record {
            write!(out, "{}", self.get_delimiter_string())?;
        }
        if object.is_null() {
            write!(out, "{}", value)
        } else if self.cf_is_quote_character_set() {
            self.cf_print_with_quotes(object, value, out, new_record)
        } else if self.cf_is_escape_character_set() {
            self.cf_print_with_escapes(value, out)
        } else {
            write!(out, "{}", value)
        }
    }

    /// Outputs the trailing delimiter (if set) then record separator (if set).
    ///
    /// Ports `CSVFormat.println(Appendable)`.
    pub fn println_out<W: Write>(&self, out: &mut W) -> io::Result<()> {
        if self.get_trailing_delimiter() {
            write!(out, "{}", self.get_delimiter_string())?;
        }
        if let Some(sep) = self.get_record_separator() {
            write!(out, "{}", sep)?;
        }
        Ok(())
    }

    // isDelimiter over a char slice.
    fn cf_is_delimiter(chars: &[char], start: usize, delim: &[char]) -> bool {
        if chars.get(start) != Some(&delim[0]) {
            return false;
        }
        if start + delim.len() > chars.len() {
            return false;
        }
        for i in 1..delim.len() {
            if chars[start + i] != delim[i] {
                return false;
            }
        }
        true
    }

    // endsWithDelimiterPrefix ported.
    fn cf_ends_with_delimiter_prefix(chars: &[char], delim: &[char]) -> bool {
        let delim_len = delim.len();
        if delim_len < 2 {
            return false;
        }
        let len = chars.len();
        let begin = len.saturating_sub(delim_len - 1);
        for start in begin..len {
            let mut matched = true;
            for j in 0..delim_len {
                let idx = start + j;
                let c = if idx < len {
                    chars[idx]
                } else {
                    delim[idx - len]
                };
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

    fn is_trim_char(c: char) -> bool {
        c <= constants::SP
    }

    // Ports the CharSequence variant of printWithEscapes.
    fn cf_print_with_escapes<W: Write>(&self, value: &str, out: &mut W) -> io::Result<()> {
        let chars: Vec<char> = value.chars().collect();
        let end = chars.len();
        let delim: Vec<char> = self.get_delimiter_char_array();
        let delim_length = delim.len();
        let escape = self.get_escape_char();
        let quote_set = self.cf_is_quote_character_set();
        let quote = self.get_quote_character().unwrap_or('\0');
        let comment_marker_set = self.is_comment_marker_set();
        let comment_char = self.get_comment_marker().unwrap_or('\0');

        let mut start = 0usize;
        let mut pos = 0usize;
        while pos < end {
            let mut c = chars[pos];
            let is_delimiter_start = CsvFormat::cf_is_delimiter(&chars, pos, &delim);
            let is_cr = c == constants::CR;
            let is_lf = c == constants::LF;
            let is_comment = comment_marker_set && pos == 0 && c == comment_char;
            if is_cr
                || is_lf
                || c == escape
                || (quote_set && c == quote)
                || is_delimiter_start
                || is_comment
            {
                if pos > start {
                    write_chars(out, &chars[start..pos])?;
                }
                if is_lf {
                    c = 'n';
                } else if is_cr {
                    c = 'r';
                }
                self.cf_escape(c, out)?;
                if is_delimiter_start {
                    for _ in 1..delim_length {
                        pos += 1;
                        self.cf_escape(chars[pos], out)?;
                    }
                }
                start = pos + 1;
            }
            pos += 1;
        }
        if pos > start {
            write_chars(out, &chars[start..pos])?;
        }
        Ok(())
    }

    // Ports the CharSequence variant of printWithQuotes.
    fn cf_print_with_quotes<W: Write>(
        &self,
        object: &CsvValue,
        value: &str,
        out: &mut W,
        new_record: bool,
    ) -> io::Result<()> {
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();
        let delim: Vec<char> = self.get_delimiter_char_array();
        let quote_char = self.get_quote_character().unwrap();
        let escape_char = if self.cf_is_escape_character_set() {
            self.get_escape_char()
        } else {
            quote_char
        };
        let quote_mode = self.get_quote_mode().unwrap_or(QuoteMode::Minimal);

        let mut quote = false;
        let mut start = 0usize;
        let mut pos = 0usize;

        match quote_mode {
            QuoteMode::All | QuoteMode::AllNonNull => {
                quote = true;
            }
            QuoteMode::NonNumeric => {
                quote = !object.is_number();
            }
            QuoteMode::None => {
                return self.cf_print_with_escapes(value, out);
            }
            QuoteMode::Minimal => {
                if len == 0 {
                    if new_record {
                        quote = true;
                    }
                } else {
                    let c = chars[pos];
                    if c <= constants::COMMENT
                        || c.is_whitespace()
                        || (self.is_comment_marker_set()
                            && Some(c) == self.get_comment_marker())
                    {
                        quote = true;
                    } else {
                        while pos < len {
                            let c = chars[pos];
                            if c == constants::LF
                                || c == constants::CR
                                || c == quote_char
                                || c == escape_char
                                || CsvFormat::cf_is_delimiter(&chars, pos, &delim)
                            {
                                quote = true;
                                break;
                            }
                            pos += 1;
                        }
                        if !quote {
                            pos = len - 1;
                            let c = chars[pos];
                            if CsvFormat::is_trim_char(c) || c.is_whitespace() {
                                quote = true;
                            } else if CsvFormat::cf_ends_with_delimiter_prefix(&chars, &delim) {
                                quote = true;
                            }
                        }
                    }
                }
                if !quote {
                    write_chars(out, &chars[start..len])?;
                    return Ok(());
                }
            }
        }

        if !quote {
            write_chars(out, &chars[start..len])?;
            return Ok(());
        }

        // Encapsulation needed.
        write!(out, "{}", quote_char)?;
        while pos < len {
            let c = chars[pos];
            if c == quote_char || c == escape_char {
                write_chars(out, &chars[start..pos])?;
                write!(out, "{}", escape_char)?;
                start = pos;
            }
            pos += 1;
        }
        write_chars(out, &chars[start..pos])?;
        write!(out, "{}", quote_char)?;
        Ok(())
    }
}

fn write_chars<W: Write>(out: &mut W, chars: &[char]) -> io::Result<()> {
    let s: String = chars.iter().collect();
    out.write_all(s.as_bytes())
}

// ---- CsvPrinter --------------------------------------------------------------

/// Prints values to an underlying [`Write`] following a [`CsvFormat`].
///
/// Ports `CSVPrinter` from Apache Commons CSV (Java). The underlying writer is
/// flushed on [`CsvPrinter::close`] (when requested or auto-flush is enabled)
/// and always on [`Drop`].
pub struct CsvPrinter<W: Write> {
    // `Option` so the writer can be moved out in `close` while `Drop` stays safe.
    out: Option<W>,
    format: CsvFormat,
    new_record: bool,
    record_count: u64,
}

impl<W: Write> CsvPrinter<W> {
    /// Creates a printer writing to `out` following `format`.
    ///
    /// Prints the optional header comments and header record, matching the
    /// Java constructor.
    pub fn new(out: W, format: CsvFormat) -> io::Result<Self> {
        let mut printer = CsvPrinter {
            out: Some(out),
            format,
            new_record: true,
            record_count: 0,
        };
        if let Some(header_comments) = printer.format.get_header_comments() {
            for line in header_comments {
                printer.print_comment(&line)?;
            }
        }
        if printer.format.get_header().is_some() && !printer.format.get_skip_header_record() {
            let headers = printer.format.get_header().unwrap();
            let values: Vec<CsvValue> = headers.into_iter().map(CsvValue::Text).collect();
            printer.print_record(&values)?;
        }
        Ok(printer)
    }

    #[inline]
    fn writer(&mut self) -> &mut W {
        self.out.as_mut().expect("writer already taken by close()")
    }

    /// Returns a reference to the underlying writer.
    pub fn get_out(&self) -> &W {
        self.out.as_ref().expect("writer already taken by close()")
    }

    /// Returns the record count printed (excludes comments and headers).
    pub fn get_record_count(&self) -> u64 {
        self.record_count
    }

    /// Prints a single value as the next field, escaping/encapsulating as needed.
    pub fn print<V: Into<CsvValue>>(&mut self, value: V) -> io::Result<()> {
        self.print_raw(&value.into())
    }

    fn print_raw(&mut self, value: &CsvValue) -> io::Result<()> {
        let new_record = self.new_record;
        let format = self.format.clone();
        format.print_value(value, self.writer(), new_record)?;
        self.new_record = false;
        Ok(())
    }

    /// Prints the record separator and resets record state.
    pub fn println(&mut self) -> io::Result<()> {
        let format = self.format.clone();
        format.println_out(self.writer())?;
        self.new_record = true;
        Ok(())
    }

    fn end_of_record(&mut self) -> io::Result<()> {
        self.println()?;
        self.record_count += 1;
        Ok(())
    }

    /// Prints the given values as a record followed by the record separator.
    pub fn print_record(&mut self, values: &[CsvValue]) -> io::Result<()> {
        let format = self.format.clone();
        for (i, value) in values.iter().enumerate() {
            format.print_value(value, self.writer(), i == 0)?;
            self.new_record = false;
        }
        self.end_of_record()
    }

    /// Convenience: prints a record from anything convertible to [`CsvValue`].
    pub fn print_record_iter<I, V>(&mut self, values: I) -> io::Result<()>
    where
        I: IntoIterator<Item = V>,
        V: Into<CsvValue>,
    {
        let vals: Vec<CsvValue> = values.into_iter().map(Into::into).collect();
        self.print_record(&vals)
    }

    /// Prints a comment on its own line(s) if the format enables comments.
    ///
    /// Ports `CSVPrinter.printComment`.
    pub fn print_comment(&mut self, comment: &str) -> io::Result<()> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        if !self.new_record {
            self.println()?;
        }
        let marker = self.format.get_comment_marker().unwrap();
        write!(self.writer(), "{}", marker)?;
        write!(self.writer(), "{}", constants::SP)?;

        let chars: Vec<char> = comment.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == constants::CR {
                if i + 1 < chars.len() && chars[i + 1] == constants::LF {
                    i += 1;
                }
                self.println()?;
                write!(self.writer(), "{}", marker)?;
                write!(self.writer(), "{}", constants::SP)?;
            } else if c == constants::LF {
                self.println()?;
                write!(self.writer(), "{}", marker)?;
                write!(self.writer(), "{}", constants::SP)?;
            } else {
                write!(self.writer(), "{}", c)?;
            }
            i += 1;
        }
        self.println()
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> io::Result<()> {
        self.writer().flush()
    }

    /// Closes the printer, flushing if `flush` or the format's auto-flush is set.
    /// Consumes the printer and returns the underlying writer.
    pub fn close(mut self, flush: bool) -> io::Result<W> {
        let mut out = self.out.take().expect("writer already taken");
        if flush || self.format.get_auto_flush() {
            out.flush()?;
        }
        Ok(out)
    }
}

impl<W: Write> Drop for CsvPrinter<W> {
    fn drop(&mut self) {
        // Flush on drop, mirroring the recommended close() usage in Java.
        if let Some(out) = self.out.as_mut() {
            let _ = out.flush();
        }
    }
}

// ---- CsvFormat factory (Java: CSVFormat.print(Appendable)) ------------------

impl CsvFormat {
    /// Creates a [`CsvPrinter`] over `out` using this format.
    ///
    /// Ports `CSVFormat.print(Appendable)`.
    pub fn print<W: Write>(&self, out: W) -> io::Result<CsvPrinter<W>> {
        CsvPrinter::new(out, self.clone())
    }

    /// Formats the values as a single CSV record string.
    ///
    /// Ports `CSVFormat.format(Object...)`.
    pub fn format(&self, values: &[CsvValue]) -> String {
        let mut printer = CsvPrinter::new(Vec::new(), self.clone()).unwrap();
        printer.print_record(values).unwrap();
        let buf = printer.close(false).unwrap();
        let mut s = String::from_utf8(buf).unwrap();
        // Match Java format(): strip the trailing record separator.
        if let Some(sep) = self.get_record_separator() {
            if s.ends_with(sep) {
                let new_len = s.len() - sep.len();
                s.truncate(new_len);
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_format::{Builder, CsvFormat};

    fn print_to_string(fmt: &CsvFormat, f: impl FnOnce(&mut CsvPrinter<Vec<u8>>)) -> String {
        let mut printer = CsvPrinter::new(Vec::new(), fmt.clone()).unwrap();
        f(&mut printer);
        let out = printer.close(false).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn simple_record_default_format() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_record_iter(["a", "b", "c"]).unwrap();
        });
        assert_eq!(s, "a,b,c\r\n");
    }

    #[test]
    fn quotes_field_containing_delimiter() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_record_iter(["a,b", "c"]).unwrap();
        });
        assert_eq!(s, "\"a,b\",c\r\n");
    }

    #[test]
    fn quotes_field_containing_quote_and_doubles_it() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_record_iter([r#"a"b"#]).unwrap();
        });
        assert_eq!(s, "\"a\"\"b\"\r\n");
    }

    #[test]
    fn quotes_field_containing_newline() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_record_iter(["a\nb"]).unwrap();
        });
        assert_eq!(s, "\"a\nb\"\r\n");
    }

    #[test]
    fn empty_first_field_in_new_record_is_quoted_minimal() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print("").unwrap();
            p.println().unwrap();
        });
        assert_eq!(s, "\"\"\r\n");
    }

    #[test]
    fn empty_non_first_field_not_quoted() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_record_iter(["a", ""]).unwrap();
        });
        assert_eq!(s, "a,\r\n");
    }

    #[test]
    fn leading_space_is_quoted_minimal() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_record_iter([" a"]).unwrap();
        });
        assert_eq!(s, "\" a\"\r\n");
    }

    #[test]
    fn trailing_space_is_quoted_minimal() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_record_iter(["a "]).unwrap();
        });
        assert_eq!(s, "\"a \"\r\n");
    }

    #[test]
    fn plain_value_not_quoted() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_record_iter(["hello"]).unwrap();
        });
        assert_eq!(s, "hello\r\n");
    }

    #[test]
    fn null_value_default_empty() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_record(&[CsvValue::Text("a".into()), CsvValue::Null])
                .unwrap();
        });
        assert_eq!(s, "a,\r\n");
    }

    #[test]
    fn null_value_with_null_string() {
        let fmt = Builder::create()
            .set_null_string(Some("NULL".to_owned()))
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record(&[CsvValue::Text("a".into()), CsvValue::Null])
                .unwrap();
        });
        assert_eq!(s, "a,NULL\r\n");
    }

    #[test]
    fn null_value_quote_all_uses_quoted_null_string() {
        let fmt = Builder::create()
            .set_null_string(Some("NULL".to_owned()))
            .set_quote_mode(Some(QuoteMode::All))
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record(&[CsvValue::Null]).unwrap();
        });
        assert_eq!(s, "\"NULL\"\r\n");
    }

    #[test]
    fn quote_mode_all_quotes_everything() {
        let fmt = Builder::create()
            .set_quote_mode(Some(QuoteMode::All))
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a", "b"]).unwrap();
        });
        assert_eq!(s, "\"a\",\"b\"\r\n");
    }

    #[test]
    fn quote_mode_all_non_null_quotes_text_not_null() {
        let fmt = Builder::create()
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .set_null_string(Some("N".to_owned()))
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record(&[CsvValue::Text("a".into()), CsvValue::Null])
                .unwrap();
        });
        assert_eq!(s, "\"a\",N\r\n");
    }

    #[test]
    fn quote_mode_non_numeric_quotes_text_not_numbers() {
        let fmt = Builder::create()
            .set_quote_mode(Some(QuoteMode::NonNumeric))
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record(&[CsvValue::Text("a".into()), CsvValue::Number("1".into())])
                .unwrap();
        });
        assert_eq!(s, "\"a\",1\r\n");
    }

    #[test]
    fn quote_mode_none_escapes_special_chars() {
        let fmt = Builder::create()
            .set_escape(Some('\\'))
            .unwrap()
            .set_quote_mode(Some(QuoteMode::None))
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a,b"]).unwrap();
        });
        assert_eq!(s, "a\\,b\r\n");
    }

    #[test]
    fn escape_mode_no_quote_escapes_delimiter_and_newline() {
        let fmt = Builder::create()
            .set_quote(None)
            .unwrap()
            .set_escape(Some('\\'))
            .unwrap()
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a,b\nc"]).unwrap();
        });
        assert_eq!(s, "a\\,b\\nc\r\n");
    }

    #[test]
    fn escape_mode_escapes_cr_as_r() {
        let fmt = Builder::create()
            .set_quote(None)
            .unwrap()
            .set_escape(Some('\\'))
            .unwrap()
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a\rb"]).unwrap();
        });
        assert_eq!(s, "a\\rb\r\n");
    }

    #[test]
    fn record_separator_lf() {
        let fmt = Builder::create()
            .set_record_separator_char('\n')
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a", "b"]).unwrap();
        });
        assert_eq!(s, "a,b\n");
    }

    #[test]
    fn trailing_delimiter() {
        let fmt = Builder::create().set_trailing_delimiter(true).build().unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a", "b"]).unwrap();
        });
        assert_eq!(s, "a,b,\r\n");
    }

    #[test]
    fn custom_delimiter() {
        let fmt = Builder::create()
            .set_delimiter_char(';')
            .unwrap()
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a", "b"]).unwrap();
        });
        assert_eq!(s, "a;b\r\n");
    }

    #[test]
    fn header_is_printed_on_construction() {
        let fmt = Builder::create()
            .set_header(Some(vec!["h1".to_owned(), "h2".to_owned()]))
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a", "b"]).unwrap();
        });
        assert_eq!(s, "h1,h2\r\na,b\r\n");
    }

    #[test]
    fn header_skipped_when_skip_header_record() {
        let fmt = Builder::create()
            .set_header(Some(vec!["h1".to_owned()]))
            .set_skip_header_record(true)
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a"]).unwrap();
        });
        assert_eq!(s, "a\r\n");
    }

    #[test]
    fn header_comments_printed() {
        let fmt = Builder::create()
            .set_comment_marker(Some('#'))
            .unwrap()
            .set_header_comments(Some(vec!["hello".to_owned()]))
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a"]).unwrap();
        });
        assert_eq!(s, "# hello\r\na\r\n");
    }

    #[test]
    fn print_comment_disabled_when_no_marker() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_comment("ignored").unwrap();
            p.print_record_iter(["a"]).unwrap();
        });
        assert_eq!(s, "a\r\n");
    }

    #[test]
    fn print_comment_multiline() {
        let fmt = Builder::create()
            .set_comment_marker(Some('#'))
            .unwrap()
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_comment("line1\nline2").unwrap();
        });
        assert_eq!(s, "# line1\r\n# line2\r\n");
    }

    #[test]
    fn print_comment_crlf_collapsed() {
        let fmt = Builder::create()
            .set_comment_marker(Some('#'))
            .unwrap()
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_comment("a\r\nb").unwrap();
        });
        assert_eq!(s, "# a\r\n# b\r\n");
    }

    #[test]
    fn record_count_increments() {
        let mut p = CsvPrinter::new(Vec::new(), CsvFormat::default_format()).unwrap();
        assert_eq!(p.get_record_count(), 0);
        p.print_record_iter(["a"]).unwrap();
        p.print_record_iter(["b"]).unwrap();
        assert_eq!(p.get_record_count(), 2);
    }

    #[test]
    fn record_count_includes_header_like_java() {
        // Java's constructor prints the header via printRecord, which
        // increments recordCount, so the header counts toward the total.
        let fmt = Builder::create()
            .set_header(Some(vec!["h".to_owned()]))
            .build()
            .unwrap();
        let mut p = CsvPrinter::new(Vec::new(), fmt).unwrap();
        assert_eq!(p.get_record_count(), 1);
        p.print_record_iter(["a"]).unwrap();
        assert_eq!(p.get_record_count(), 2);
    }

    #[test]
    fn multiple_records() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print_record_iter(["a", "b"]).unwrap();
            p.print_record_iter(["c", "d"]).unwrap();
        });
        assert_eq!(s, "a,b\r\nc,d\r\n");
    }

    #[test]
    fn print_then_println_manual() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.print("a").unwrap();
            p.print("b").unwrap();
            p.println().unwrap();
        });
        assert_eq!(s, "a,b\r\n");
    }

    #[test]
    fn empty_line_via_println() {
        let s = print_to_string(&CsvFormat::default_format(), |p| {
            p.println().unwrap();
        });
        assert_eq!(s, "\r\n");
    }

    #[test]
    fn format_helper_strips_record_separator() {
        let fmt = CsvFormat::default_format();
        let s = fmt.format(&[CsvValue::Text("a".into()), CsvValue::Text("b,c".into())]);
        assert_eq!(s, "a,\"b,c\"");
    }

    #[test]
    fn format_factory_via_csvformat_print() {
        let fmt = CsvFormat::default_format();
        let mut printer = fmt.print(Vec::new()).unwrap();
        printer.print_record_iter(["x", "y"]).unwrap();
        let out = printer.close(false).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "x,y\r\n");
    }

    #[test]
    fn escape_char_in_quoted_value_is_doubled() {
        // mongodb-style: escape == quote == "
        let fmt = CsvFormat::mongodb_csv();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter([r#"a"b"#]).unwrap();
        });
        assert_eq!(s, "\"a\"\"b\"\r\n");
    }

    #[test]
    fn distinct_escape_char_in_quotes() {
        // quote=" escape=\  ; a backslash inside a quoted value gets escaped.
        let fmt = Builder::create()
            .set_escape(Some('\\'))
            .unwrap()
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a\\,b"]).unwrap();
        });
        assert_eq!(s, "\"a\\\\,b\"\r\n");
    }

    #[test]
    fn multichar_delimiter_trailing_prefix_is_quoted() {
        let fmt = Builder::create()
            .set_delimiter("||".to_owned())
            .unwrap()
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["a|"]).unwrap();
        });
        assert_eq!(s, "\"a|\"\r\n");
    }

    #[test]
    fn leading_comment_char_escaped_in_escape_mode() {
        let fmt = Builder::create()
            .set_quote(None)
            .unwrap()
            .set_escape(Some('\\'))
            .unwrap()
            .set_comment_marker(Some('#'))
            .unwrap()
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["#c"]).unwrap();
        });
        assert_eq!(s, "\\#c\r\n");
    }

    #[test]
    fn leading_comment_char_quoted_minimal() {
        let fmt = Builder::create()
            .set_comment_marker(Some('#'))
            .unwrap()
            .build()
            .unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["#c"]).unwrap();
        });
        assert_eq!(s, "\"#c\"\r\n");
    }

    #[test]
    fn trim_applies_to_values() {
        let fmt = Builder::create().set_trim(true).build().unwrap();
        let s = print_to_string(&fmt, |p| {
            p.print_record_iter(["  a  "]).unwrap();
        });
        assert_eq!(s, "a\r\n");
    }

    #[test]
    fn close_returns_writer() {
        let printer = CsvPrinter::new(Vec::new(), CsvFormat::default_format()).unwrap();
        let out = printer.close(true).unwrap();
        assert_eq!(out.len(), 0);
    }
}
