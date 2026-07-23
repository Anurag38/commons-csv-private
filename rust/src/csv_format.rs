use std::collections::HashSet;
use std::fmt;
use std::io::{self, Read, Write};

use crate::constants;
use crate::csv_exception::CsvError;
use crate::csv_parser::CsvParser;
use crate::csv_printer::CsvPrinter;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::quote_mode::QuoteMode;

// Note: ResultSet/SQL/JDBC-based setHeader overloads are omitted — no JDBC in std Rust.

// ─────────────────────────────────────────────────────────────────────────────
// Builder
// ─────────────────────────────────────────────────────────────────────────────

/// Fluent builder for [`CsvFormat`].
#[derive(Debug, Clone)]
pub struct Builder {
    allow_missing_column_names: bool,
    auto_flush: bool,
    comment_marker: Option<char>,
    delimiter: String,
    duplicate_header_mode: DuplicateHeaderMode,
    escape_character: Option<char>,
    header_comments: Option<Vec<String>>,
    headers: Option<Vec<String>>,
    ignore_empty_lines: bool,
    ignore_header_case: bool,
    ignore_surrounding_spaces: bool,
    lenient_eof: bool,
    max_rows: i64,
    null_string: Option<String>,
    quote_character: Option<char>,
    quoted_null_string: Option<String>,
    quote_mode: Option<QuoteMode>,
    record_separator: Option<String>,
    skip_header_record: bool,
    trailing_data: bool,
    trailing_delimiter: bool,
    trim: bool,
}

impl Builder {
    /// Creates a new default builder — like `RFC4180` but allowing empty lines.
    pub fn create() -> Self {
        Builder::new()
            .set_delimiter_str(constants::COMMA)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_str(constants::CRLF)
            .set_ignore_empty_lines(true)
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowAll)
    }

    /// Creates a builder pre-populated from an existing format.
    pub fn create_from(fmt: &CsvFormat) -> Self {
        Builder {
            allow_missing_column_names: fmt.allow_missing_column_names,
            auto_flush: fmt.auto_flush,
            comment_marker: fmt.comment_marker,
            delimiter: fmt.delimiter.clone(),
            duplicate_header_mode: fmt.duplicate_header_mode,
            escape_character: fmt.escape_character,
            header_comments: fmt.header_comments.clone(),
            headers: fmt.headers.clone(),
            ignore_empty_lines: fmt.ignore_empty_lines,
            ignore_header_case: fmt.ignore_header_case,
            ignore_surrounding_spaces: fmt.ignore_surrounding_spaces,
            lenient_eof: fmt.lenient_eof,
            max_rows: fmt.max_rows,
            null_string: fmt.null_string.clone(),
            quote_character: fmt.quote_character,
            quoted_null_string: fmt.quoted_null_string.clone(),
            quote_mode: fmt.quote_mode,
            record_separator: fmt.record_separator.clone(),
            skip_header_record: fmt.skip_header_record,
            trailing_data: fmt.trailing_data,
            trailing_delimiter: fmt.trailing_delimiter,
            trim: fmt.trim,
        }
    }

    fn new() -> Self {
        Builder {
            allow_missing_column_names: false,
            auto_flush: false,
            comment_marker: None,
            delimiter: String::new(),
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            escape_character: None,
            header_comments: None,
            headers: None,
            ignore_empty_lines: false,
            ignore_header_case: false,
            ignore_surrounding_spaces: false,
            lenient_eof: false,
            max_rows: 0,
            null_string: None,
            quote_character: None,
            quoted_null_string: None,
            quote_mode: None,
            record_separator: None,
            skip_header_record: false,
            trailing_data: false,
            trailing_delimiter: false,
            trim: false,
        }
    }

    /// Builds the [`CsvFormat`], validating all settings.
    pub fn get(self) -> Result<CsvFormat, String> {
        CsvFormat::from_builder(self)
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v;
        self
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.auto_flush = v;
        self
    }

    pub fn set_comment_marker_char(mut self, c: char) -> Self {
        self.comment_marker = Some(c);
        self
    }

    pub fn set_comment_marker(mut self, c: Option<char>) -> Self {
        if let Some(ch) = c {
            if is_line_break(ch) {
                panic!("The comment start marker character cannot be a line break");
            }
        }
        self.comment_marker = c;
        self
    }

    pub fn set_delimiter_char(self, c: char) -> Self {
        self.set_delimiter_str(&c.to_string())
    }

    pub fn set_delimiter_str(mut self, s: &str) -> Self {
        if contains_line_break(s) {
            panic!("The delimiter cannot be a line break");
        }
        if s.is_empty() {
            panic!("The delimiter cannot be empty");
        }
        self.delimiter = s.to_string();
        self
    }

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        self.duplicate_header_mode = mode;
        self
    }

    pub fn set_escape_char(mut self, c: char) -> Self {
        if is_line_break(c) {
            panic!("The escape character cannot be a line break");
        }
        self.escape_character = Some(c);
        self
    }

    pub fn set_escape(mut self, c: Option<char>) -> Self {
        if let Some(ch) = c {
            if is_line_break(ch) {
                panic!("The escape character cannot be a line break");
            }
        }
        self.escape_character = c;
        self
    }

    pub fn set_header(mut self, headers: Option<Vec<String>>) -> Self {
        self.headers = headers;
        self
    }

    pub fn set_header_comments(mut self, comments: Option<Vec<String>>) -> Self {
        self.header_comments = comments;
        self
    }

    pub fn set_ignore_empty_lines(mut self, v: bool) -> Self {
        self.ignore_empty_lines = v;
        self
    }

    pub fn set_ignore_header_case(mut self, v: bool) -> Self {
        self.ignore_header_case = v;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.ignore_surrounding_spaces = v;
        self
    }

    pub fn set_lenient_eof(mut self, v: bool) -> Self {
        self.lenient_eof = v;
        self
    }

    pub fn set_max_rows(mut self, v: i64) -> Self {
        self.max_rows = v;
        self
    }

    pub fn set_null_string(mut self, s: Option<String>) -> Self {
        self.null_string = s;
        self = self.recompute_quoted_null_string();
        self
    }

    pub fn set_quote_char(mut self, c: char) -> Self {
        if is_line_break(c) {
            panic!("The quoteCharacter cannot be a line break");
        }
        self.quote_character = Some(c);
        self = self.recompute_quoted_null_string();
        self
    }

    pub fn set_quote(mut self, c: Option<char>) -> Self {
        if let Some(ch) = c {
            if is_line_break(ch) {
                panic!("The quoteCharacter cannot be a line break");
            }
        }
        self.quote_character = c;
        self = self.recompute_quoted_null_string();
        self
    }

    pub fn set_quote_mode(mut self, mode: Option<QuoteMode>) -> Self {
        self.quote_mode = mode;
        self
    }

    pub fn set_record_separator_char(self, c: char) -> Self {
        self.set_record_separator_str(&c.to_string())
    }

    pub fn set_record_separator_str(mut self, s: &str) -> Self {
        self.record_separator = Some(s.to_string());
        self
    }

    pub fn set_record_separator(mut self, s: Option<String>) -> Self {
        self.record_separator = s;
        self
    }

    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.skip_header_record = v;
        self
    }

    pub fn set_trailing_data(mut self, v: bool) -> Self {
        self.trailing_data = v;
        self
    }

    pub fn set_trailing_delimiter(mut self, v: bool) -> Self {
        self.trailing_delimiter = v;
        self
    }

    pub fn set_trim(mut self, v: bool) -> Self {
        self.trim = v;
        self
    }

    fn recompute_quoted_null_string(mut self) -> Self {
        let q = self.quote_character.unwrap_or(constants::DOUBLE_QUOTE_CHAR);
        self.quoted_null_string = self.null_string.as_ref().map(|n| format!("{}{}{}", q, n, q));
        self
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// CsvFormat
// ─────────────────────────────────────────────────────────────────────────────

/// Specifies the format of a CSV file for parsing and writing.
///
/// Immutable. Create via [`Builder`] or one of the predefined format constants.
#[derive(Debug, Clone)]
pub struct CsvFormat {
    allow_missing_column_names: bool,
    auto_flush: bool,
    comment_marker: Option<char>,
    delimiter: String,
    duplicate_header_mode: DuplicateHeaderMode,
    escape_character: Option<char>,
    header_comments: Option<Vec<String>>,
    headers: Option<Vec<String>>,
    ignore_empty_lines: bool,
    ignore_header_case: bool,
    ignore_surrounding_spaces: bool,
    lenient_eof: bool,
    max_rows: i64,
    null_string: Option<String>,
    quote_character: Option<char>,
    quoted_null_string: Option<String>,
    quote_mode: Option<QuoteMode>,
    record_separator: Option<String>,
    skip_header_record: bool,
    trailing_data: bool,
    trailing_delimiter: bool,
    trim: bool,
}

impl CsvFormat {
    fn from_builder(b: Builder) -> Result<Self, String> {
        let fmt = CsvFormat {
            allow_missing_column_names: b.allow_missing_column_names,
            auto_flush: b.auto_flush,
            comment_marker: b.comment_marker,
            delimiter: b.delimiter,
            duplicate_header_mode: b.duplicate_header_mode,
            escape_character: b.escape_character,
            header_comments: b.header_comments,
            headers: b.headers,
            ignore_empty_lines: b.ignore_empty_lines,
            ignore_header_case: b.ignore_header_case,
            ignore_surrounding_spaces: b.ignore_surrounding_spaces,
            lenient_eof: b.lenient_eof,
            max_rows: b.max_rows,
            null_string: b.null_string,
            quote_character: b.quote_character,
            quoted_null_string: b.quoted_null_string,
            quote_mode: b.quote_mode,
            record_separator: b.record_separator,
            skip_header_record: b.skip_header_record,
            trailing_data: b.trailing_data,
            trailing_delimiter: b.trailing_delimiter,
            trim: b.trim,
        };
        fmt.validate()?;
        Ok(fmt)
    }

    /// Returns a new [`Builder`] pre-populated from this format.
    pub fn builder(&self) -> Builder {
        Builder::create_from(self)
    }

    // ── Predefined format constructors ────────────────────────────────────────

    /// Standard Comma Separated Value format — RFC4180 but allowing empty lines.
    pub fn default_format() -> CsvFormat {
        Builder::create().get().expect("DEFAULT format is always valid")
    }

    /// Microsoft Excel format.
    pub fn excel() -> CsvFormat {
        Self::default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .set_trailing_data(true)
            .set_lenient_eof(true)
            .get()
            .expect("EXCEL format is always valid")
    }

    /// Default Informix CSV UNLOAD format.
    pub fn informix_unload() -> CsvFormat {
        Self::default_format()
            .builder()
            .set_delimiter_char(constants::PIPE)
            .set_escape_char(constants::BACKSLASH)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .get()
            .expect("INFORMIX_UNLOAD format is always valid")
    }

    /// Default Informix CSV UNLOAD format (escaping disabled).
    pub fn informix_unload_csv() -> CsvFormat {
        Self::default_format()
            .builder()
            .set_delimiter_char(',')
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .get()
            .expect("INFORMIX_UNLOAD_CSV format is always valid")
    }

    /// Default MongoDB CSV format.
    pub fn mongodb_csv() -> CsvFormat {
        Self::default_format()
            .builder()
            .set_delimiter_char(',')
            .set_escape_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_mode(Some(QuoteMode::Minimal))
            .get()
            .expect("MONGODB_CSV format is always valid")
    }

    /// Default MongoDB TSV format.
    pub fn mongodb_tsv() -> CsvFormat {
        Self::default_format()
            .builder()
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_skip_header_record(false)
            .get()
            .expect("MONGODB_TSV format is always valid")
    }

    /// Default MySQL format.
    pub fn mysql() -> CsvFormat {
        Self::default_format()
            .builder()
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .set_record_separator_char(constants::LF)
            .set_null_string(Some(constants::SQL_NULL_STRING.to_string()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .get()
            .expect("MYSQL format is always valid")
    }

    /// Default Oracle SQL*Loader format.
    pub fn oracle() -> CsvFormat {
        let sep = if cfg!(windows) { "\r\n" } else { "\n" };
        Self::default_format()
            .builder()
            .set_delimiter_char(',')
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_null_string(Some(constants::SQL_NULL_STRING.to_string()))
            .set_trim(true)
            .set_record_separator_str(sep)
            .set_quote_mode(Some(QuoteMode::Minimal))
            .get()
            .expect("ORACLE format is always valid")
    }

    /// Default PostgreSQL CSV format.
    pub fn postgresql_csv() -> CsvFormat {
        Self::default_format()
            .builder()
            .set_delimiter_char(',')
            .set_escape(None)
            .set_ignore_empty_lines(false)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .set_null_string(Some(constants::EMPTY.to_string()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .get()
            .expect("POSTGRESQL_CSV format is always valid")
    }

    /// Default PostgreSQL Text format.
    pub fn postgresql_text() -> CsvFormat {
        Self::default_format()
            .builder()
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .set_record_separator_char(constants::LF)
            .set_null_string(Some(constants::SQL_NULL_STRING.to_string()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .get()
            .expect("POSTGRESQL_TEXT format is always valid")
    }

    /// RFC4180 format.
    pub fn rfc4180() -> CsvFormat {
        Self::default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .get()
            .expect("RFC4180 format is always valid")
    }

    /// Tab-Delimited Format.
    pub fn tdf() -> CsvFormat {
        Self::default_format()
            .builder()
            .set_delimiter_char(constants::TAB)
            .set_ignore_surrounding_spaces(true)
            .get()
            .expect("TDF format is always valid")
    }

    /// Creates a new format from scratch with only the delimiter set.
    pub fn new_format(delimiter: char) -> Result<CsvFormat, String> {
        Builder::new()
            .set_delimiter_char(delimiter)
            .get()
    }

    /// Parses the given reader using this format, returning a [`CsvParser`].
    ///
    /// Mirrors `CSVFormat.parse(Reader)` in Java.
    pub fn parse<R: Read>(&self, reader: R) -> Result<CsvParser<R>, CsvError> {
        CsvParser::new(reader, self.clone())
    }

    /// Creates a [`CsvPrinter`] that writes to the given writer using this format.
    ///
    /// Mirrors `CSVFormat.print(Appendable)` in Java.
    pub fn print<W: Write>(&self, out: W) -> Result<CsvPrinter<W>, CsvError> {
        CsvPrinter::new(out, self.clone())
    }

    // ── Validation ───────────────────────────────────────────────────────────

    fn validate(&self) -> Result<(), String> {
        if let Some(q) = self.quote_character {
            if self.delimiter.contains(q) {
                return Err(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    q
                ));
            }
        }
        if let Some(e) = self.escape_character {
            if self.delimiter.contains(e) {
                return Err(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    e
                ));
            }
        }
        if let Some(c) = self.comment_marker {
            if self.delimiter.contains(c) {
                return Err(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    c
                ));
            }
        }
        if let (Some(q), Some(c)) = (self.quote_character, self.comment_marker) {
            if q == c {
                return Err(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    c
                ));
            }
        }
        if let (Some(e), Some(c)) = (self.escape_character, self.comment_marker) {
            if e == c {
                return Err(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    c
                ));
            }
        }
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err("Quote mode set to NONE but no escape character is set".to_string());
        }
        // Validate headers for duplicates
        if let Some(ref hdrs) = self.headers {
            if self.duplicate_header_mode != DuplicateHeaderMode::AllowAll {
                let empty_dups_allowed = self.duplicate_header_mode == DuplicateHeaderMode::AllowEmpty;
                let mut seen: HashSet<String> = HashSet::new();
                for h in hdrs {
                    let blank = is_blank(h);
                    let key = if blank { String::new() } else { h.clone() };
                    if !seen.insert(key) {
                        if !(blank && empty_dups_allowed) {
                            return Err(format!(
                                "The header contains a duplicate name: \"{}\" in {:?}. \
                                 If this is valid then use Builder::set_duplicate_header_mode().",
                                h, hdrs
                            ));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    // ── Getters ───────────────────────────────────────────────────────────────

    pub fn get_allow_missing_column_names(&self) -> bool { self.allow_missing_column_names }
    pub fn get_auto_flush(&self) -> bool { self.auto_flush }
    pub fn get_comment_marker(&self) -> Option<char> { self.comment_marker }
    pub fn get_delimiter(&self) -> char { self.delimiter.chars().next().unwrap_or(',') }
    pub fn get_delimiter_string(&self) -> &str { &self.delimiter }
    pub fn get_delimiter_chars(&self) -> Vec<char> { self.delimiter.chars().collect() }
    pub fn get_duplicate_header_mode(&self) -> DuplicateHeaderMode { self.duplicate_header_mode }
    pub fn get_escape_character(&self) -> Option<char> { self.escape_character }
    pub fn get_escape_char(&self) -> char { self.escape_character.unwrap_or('\0') }
    pub fn get_header(&self) -> Option<Vec<String>> { self.headers.clone() }
    pub fn get_header_comments(&self) -> Option<Vec<String>> { self.header_comments.clone() }
    pub fn get_ignore_empty_lines(&self) -> bool { self.ignore_empty_lines }
    pub fn get_ignore_header_case(&self) -> bool { self.ignore_header_case }
    pub fn get_ignore_surrounding_spaces(&self) -> bool { self.ignore_surrounding_spaces }
    pub fn get_lenient_eof(&self) -> bool { self.lenient_eof }
    pub fn get_max_rows(&self) -> i64 { self.max_rows }
    pub fn get_null_string(&self) -> Option<&str> { self.null_string.as_deref() }
    pub fn get_quote_character(&self) -> Option<char> { self.quote_character }
    pub fn get_quote_mode(&self) -> Option<QuoteMode> { self.quote_mode }
    pub fn get_record_separator(&self) -> Option<&str> { self.record_separator.as_deref() }
    pub fn get_skip_header_record(&self) -> bool { self.skip_header_record }
    pub fn get_trailing_data(&self) -> bool { self.trailing_data }
    pub fn get_trailing_delimiter(&self) -> bool { self.trailing_delimiter }
    pub fn get_trim(&self) -> bool { self.trim }

    pub fn is_comment_marker_set(&self) -> bool { self.comment_marker.is_some() }
    pub fn is_escape_character_set(&self) -> bool { self.escape_character.is_some() }
    pub fn is_null_string_set(&self) -> bool { self.null_string.is_some() }
    pub fn is_quote_character_set(&self) -> bool { self.quote_character.is_some() }
    pub fn use_max_rows(&self) -> bool { self.max_rows > 0 }
    pub fn use_row(&self, row_num: i64) -> bool { !self.use_max_rows() || row_num <= self.max_rows }

    // ── Printing helpers (used by CSVPrinter) ─────────────────────────────────

    /// Appends the trailing delimiter (if set) and record separator (if set) to `out`.
    pub fn println<W: Write>(&self, out: &mut W) -> io::Result<()> {
        if self.trailing_delimiter {
            out.write_all(self.delimiter.as_bytes())?;
        }
        if let Some(ref sep) = self.record_separator {
            out.write_all(sep.as_bytes())?;
        }
        Ok(())
    }

    /// Formats `values` as a single CSV record string (no trailing record separator).
    pub fn format_values(&self, values: &[&str]) -> io::Result<String> {
        let mut buf: Vec<u8> = Vec::new();
        for (i, v) in values.iter().enumerate() {
            self.print_value(v, &mut buf, i == 0)?;
        }
        Ok(String::from_utf8(buf).expect("CSV output is always valid UTF-8"))
    }

    /// Prints one value to `out`.  `new_record` is true when this is the first value on the line.
    ///
    /// Mirrors `CSVFormat.print(Object, Appendable, boolean)`.
    pub fn print_value<W: Write>(&self, value: &str, out: &mut W, new_record: bool) -> io::Result<()> {
        let trimmed: std::borrow::Cow<str> = if self.trim {
            std::borrow::Cow::Owned(value.trim().to_string())
        } else {
            std::borrow::Cow::Borrowed(value)
        };
        self.print_char_seq(&trimmed, out, new_record)
    }

    /// Prints an explicitly-null value (i.e. the configured null string or empty).
    ///
    /// Mirrors Java: for null objects the value is appended directly (bypassing quoting)
    /// because quotedNullString is already pre-formatted with the surrounding quotes.
    pub fn print_null<W: Write>(&self, out: &mut W, new_record: bool) -> io::Result<()> {
        if !new_record {
            out.write_all(self.delimiter.as_bytes())?;
        }
        let text: &str = if self.null_string.is_none() {
            ""
        } else if self.quote_mode == Some(QuoteMode::All) {
            self.quoted_null_string.as_deref().unwrap_or("")
        } else {
            self.null_string.as_deref().unwrap_or("")
        };
        out.write_all(text.as_bytes())
    }

    /// Core printing logic: decides whether to quote, escape, or write raw.
    fn print_char_seq<W: Write>(&self, value: &str, out: &mut W, new_record: bool) -> io::Result<()> {
        if !new_record {
            out.write_all(self.delimiter.as_bytes())?;
        }
        if self.is_quote_character_set() {
            self.print_with_quotes(value, out, new_record)
        } else if self.is_escape_character_set() {
            self.print_with_escapes(value, out)
        } else {
            out.write_all(value.as_bytes())
        }
    }

    /// Writes `value` with escaping.  Called only when escape character is set.
    fn print_with_escapes<W: Write>(&self, value: &str, out: &mut W) -> io::Result<()> {
        let chars: Vec<char> = value.chars().collect();
        let delim_chars: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim_chars.len();
        let escape = self.escape_character.unwrap();
        let quote_char = self.quote_character;
        let comment_char = self.comment_marker;

        let mut start = 0usize; // byte offset
        let mut pos = 0usize;   // char index

        while pos < chars.len() {
            let c = chars[pos];
            let is_delim_start = is_delimiter(c, &chars, pos, &delim_chars, delim_len);
            let is_cr = c == constants::CR;
            let is_lf = c == constants::LF;
            let is_comment = comment_char.map_or(false, |cc| pos == 0 && c == cc);

            let needs_escape = is_cr
                || is_lf
                || c == escape
                || quote_char.map_or(false, |q| c == q)
                || is_delim_start
                || is_comment;

            if needs_escape {
                // flush segment before this char
                let byte_start = char_to_byte_offset(value, start);
                let byte_pos = char_to_byte_offset(value, pos);
                if byte_pos > byte_start {
                    out.write_all(&value.as_bytes()[byte_start..byte_pos])?;
                }

                let escaped = if is_lf { 'n' } else if is_cr { 'r' } else { c };
                write_char(escape, out)?;
                write_char(escaped, out)?;

                if is_delim_start {
                    for k in 1..delim_len {
                        write_char(escape, out)?;
                        write_char(chars[pos + k], out)?;
                    }
                    pos += delim_len - 1;
                }
                start = pos + 1;
            }
            pos += 1;
        }
        let byte_start = char_to_byte_offset(value, start);
        out.write_all(&value.as_bytes()[byte_start..])?;
        Ok(())
    }

    /// Writes `value` with quoting.  Called only when quote character is set.
    fn print_with_quotes<W: Write>(&self, value: &str, out: &mut W, new_record: bool) -> io::Result<()> {
        let quote_char = self.quote_character.unwrap();
        let escape_char = if self.is_escape_character_set() {
            self.escape_character.unwrap()
        } else {
            quote_char
        };
        let delim_chars: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim_chars.len();
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();

        let mode = self.quote_mode.unwrap_or(QuoteMode::Minimal);

        let need_quote = match mode {
            QuoteMode::All | QuoteMode::AllNonNull => true,
            QuoteMode::NonNumeric => true, // in Rust we treat all str as non-numeric
            QuoteMode::None => {
                self.print_with_escapes(value, out)?;
                return Ok(());
            }
            QuoteMode::Minimal => {
                self.decide_minimal_quote(&chars, quote_char, escape_char, &delim_chars, delim_len, new_record)
            }
        };

        if !need_quote {
            out.write_all(value.as_bytes())?;
            return Ok(());
        }

        // Encapsulate
        write_char(quote_char, out)?;
        let mut start = 0usize; // char index
        let mut pos = 0usize;
        while pos < len {
            let c = chars[pos];
            if c == quote_char || c == escape_char {
                let byte_start = char_to_byte_offset(value, start);
                let byte_pos = char_to_byte_offset(value, pos);
                out.write_all(&value.as_bytes()[byte_start..byte_pos])?;
                write_char(escape_char, out)?;
                start = pos;
            }
            pos += 1;
        }
        let byte_start = char_to_byte_offset(value, start);
        out.write_all(&value.as_bytes()[byte_start..])?;
        write_char(quote_char, out)?;
        Ok(())
    }

    fn decide_minimal_quote(
        &self,
        chars: &[char],
        quote_char: char,
        escape_char: char,
        delim_chars: &[char],
        delim_len: usize,
        new_record: bool,
    ) -> bool {
        let len = chars.len();
        if len == 0 {
            return new_record;
        }
        let first = chars[0];
        let comment_char = self.comment_marker;
        // Leading character checks
        if (first as u32) <= (constants::COMMENT as u32)
            || first.is_whitespace()
            || comment_char.map_or(false, |cc| first == cc)
        {
            return true;
        }
        // Scan for characters that require quoting
        for (pos, &c) in chars.iter().enumerate() {
            if c == constants::LF
                || c == constants::CR
                || c == quote_char
                || c == escape_char
                || is_delimiter(c, chars, pos, delim_chars, delim_len)
            {
                return true;
            }
        }
        // Check trailing character
        let last = chars[len - 1];
        if is_trim_char(last) || last.is_whitespace() {
            return true;
        }
        // Check for straddling delimiter prefix
        ends_with_delimiter_prefix(chars, delim_chars, delim_len)
    }

    /// Prints a complete record of string values followed by the record separator.
    pub fn print_record<W: Write>(&self, out: &mut W, values: &[&str]) -> io::Result<()> {
        for (i, v) in values.iter().enumerate() {
            self.print_value(v, out, i == 0)?;
        }
        self.println(out)
    }
}

impl PartialEq for CsvFormat {
    fn eq(&self, other: &Self) -> bool {
        self.allow_missing_column_names == other.allow_missing_column_names
            && self.auto_flush == other.auto_flush
            && self.comment_marker == other.comment_marker
            && self.delimiter == other.delimiter
            && self.duplicate_header_mode == other.duplicate_header_mode
            && self.escape_character == other.escape_character
            && self.header_comments == other.header_comments
            && self.headers == other.headers
            && self.ignore_empty_lines == other.ignore_empty_lines
            && self.ignore_header_case == other.ignore_header_case
            && self.ignore_surrounding_spaces == other.ignore_surrounding_spaces
            && self.lenient_eof == other.lenient_eof
            && self.max_rows == other.max_rows
            && self.null_string == other.null_string
            && self.quote_character == other.quote_character
            && self.quote_mode == other.quote_mode
            && self.quoted_null_string == other.quoted_null_string
            && self.record_separator == other.record_separator
            && self.skip_header_record == other.skip_header_record
            && self.trailing_data == other.trailing_data
            && self.trailing_delimiter == other.trailing_delimiter
            && self.trim == other.trim
    }
}

impl fmt::Display for CsvFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Delimiter=<{}>", self.delimiter)?;
        if self.is_escape_character_set() {
            write!(f, " Escape=<{}>", self.escape_character.unwrap())?;
        }
        if self.is_quote_character_set() {
            write!(f, " QuoteChar=<{}>", self.quote_character.unwrap())?;
        }
        if let Some(qm) = self.quote_mode {
            write!(f, " QuoteMode=<{:?}>", qm)?;
        }
        if self.is_comment_marker_set() {
            write!(f, " CommentStart=<{}>", self.comment_marker.unwrap())?;
        }
        if self.is_null_string_set() {
            write!(f, " NullString=<{}>", self.null_string.as_deref().unwrap())?;
        }
        if let Some(ref sep) = self.record_separator {
            write!(f, " RecordSeparator=<{}>", sep)?;
        }
        if self.ignore_empty_lines {
            write!(f, " EmptyLines:ignored")?;
        }
        if self.ignore_surrounding_spaces {
            write!(f, " SurroundingSpaces:ignored")?;
        }
        if self.ignore_header_case {
            write!(f, " IgnoreHeaderCase:ignored")?;
        }
        write!(f, " SkipHeaderRecord:{}", self.skip_header_record)?;
        if let Some(ref hc) = self.header_comments {
            write!(f, " HeaderComments:{:?}", hc)?;
        }
        if let Some(ref h) = self.headers {
            write!(f, " Header:{:?}", h)?;
        }
        Ok(())
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Predefined enum
// ─────────────────────────────────────────────────────────────────────────────

/// Enumerates predefined formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Predefined {
    Default,
    Excel,
    InformixUnload,
    InformixUnloadCsv,
    MongoDbCsv,
    MongoDbTsv,
    MySql,
    Oracle,
    PostgresqlCsv,
    PostgresqlText,
    Rfc4180,
    Tdf,
}

impl Predefined {
    /// Returns the [`CsvFormat`] for this predefined variant.
    pub fn get_format(&self) -> CsvFormat {
        match self {
            Predefined::Default => CsvFormat::default_format(),
            Predefined::Excel => CsvFormat::excel(),
            Predefined::InformixUnload => CsvFormat::informix_unload(),
            Predefined::InformixUnloadCsv => CsvFormat::informix_unload_csv(),
            Predefined::MongoDbCsv => CsvFormat::mongodb_csv(),
            Predefined::MongoDbTsv => CsvFormat::mongodb_tsv(),
            Predefined::MySql => CsvFormat::mysql(),
            Predefined::Oracle => CsvFormat::oracle(),
            Predefined::PostgresqlCsv => CsvFormat::postgresql_csv(),
            Predefined::PostgresqlText => CsvFormat::postgresql_text(),
            Predefined::Rfc4180 => CsvFormat::rfc4180(),
            Predefined::Tdf => CsvFormat::tdf(),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Private helpers
// ─────────────────────────────────────────────────────────────────────────────

fn is_line_break(c: char) -> bool {
    c == constants::LF || c == constants::CR
}

fn contains_line_break(s: &str) -> bool {
    s.contains(constants::LF) || s.contains(constants::CR)
}

fn is_blank(s: &str) -> bool {
    s.trim().is_empty()
}

fn is_trim_char(c: char) -> bool {
    (c as u32) <= (constants::SP as u32)
}

fn is_delimiter(ch: char, seq: &[char], start: usize, delim: &[char], dlen: usize) -> bool {
    if ch != delim[0] {
        return false;
    }
    if start + dlen > seq.len() {
        return false;
    }
    for i in 1..dlen {
        if seq[start + i] != delim[i] {
            return false;
        }
    }
    true
}

/// Returns true if `value` ends with a prefix of `delim` (multi-char delimiters only).
fn ends_with_delimiter_prefix(chars: &[char], delim: &[char], dlen: usize) -> bool {
    if dlen < 2 {
        return false;
    }
    let len = chars.len();
    let first_start = if len >= dlen - 1 { len - (dlen - 1) } else { 0 };
    for start in first_start..len {
        let mut matched = true;
        for j in 0..dlen {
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

fn char_to_byte_offset(s: &str, char_index: usize) -> usize {
    s.char_indices().nth(char_index).map(|(b, _)| b).unwrap_or(s.len())
}

fn write_char<W: Write>(c: char, out: &mut W) -> io::Result<()> {
    let mut buf = [0u8; 4];
    let s = c.encode_utf8(&mut buf);
    out.write_all(s.as_bytes())
}

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    // ── Builder & predefined formats ─────────────────────────────────────────

    #[test]
    fn default_format_settings() {
        let f = CsvFormat::default_format();
        assert_eq!(f.get_delimiter_string(), ",");
        assert_eq!(f.get_quote_character(), Some('"'));
        assert_eq!(f.get_record_separator(), Some("\r\n"));
        assert!(f.get_ignore_empty_lines());
        assert_eq!(f.get_duplicate_header_mode(), DuplicateHeaderMode::AllowAll);
        assert!(!f.get_skip_header_record());
        assert!(f.get_null_string().is_none());
        assert!(f.get_escape_character().is_none());
    }

    #[test]
    fn excel_format_settings() {
        let f = CsvFormat::excel();
        assert!(!f.get_ignore_empty_lines());
        assert!(f.get_allow_missing_column_names());
        assert!(f.get_trailing_data());
        assert!(f.get_lenient_eof());
        assert_eq!(f.get_delimiter_string(), ",");
        assert_eq!(f.get_quote_character(), Some('"'));
    }

    #[test]
    fn mysql_format_settings() {
        let f = CsvFormat::mysql();
        assert_eq!(f.get_delimiter_string(), "\t");
        assert_eq!(f.get_escape_character(), Some('\\'));
        assert!(!f.get_ignore_empty_lines());
        assert!(f.get_quote_character().is_none());
        assert_eq!(f.get_record_separator(), Some("\n"));
        assert_eq!(f.get_null_string(), Some("\\N"));
        assert_eq!(f.get_quote_mode(), Some(QuoteMode::AllNonNull));
    }

    #[test]
    fn rfc4180_does_not_ignore_empty_lines() {
        let f = CsvFormat::rfc4180();
        assert!(!f.get_ignore_empty_lines());
        assert_eq!(f.get_delimiter_string(), ",");
        assert_eq!(f.get_quote_character(), Some('"'));
    }

    #[test]
    fn tdf_format_settings() {
        let f = CsvFormat::tdf();
        assert_eq!(f.get_delimiter_string(), "\t");
        assert!(f.get_ignore_surrounding_spaces());
    }

    #[test]
    fn informix_unload_settings() {
        let f = CsvFormat::informix_unload();
        assert_eq!(f.get_delimiter_string(), "|");
        assert_eq!(f.get_escape_character(), Some('\\'));
        assert_eq!(f.get_record_separator(), Some("\n"));
    }

    #[test]
    fn informix_unload_csv_settings() {
        let f = CsvFormat::informix_unload_csv();
        assert_eq!(f.get_delimiter_string(), ",");
        assert!(f.get_escape_character().is_none());
        assert_eq!(f.get_record_separator(), Some("\n"));
    }

    #[test]
    fn mongodb_csv_settings() {
        let f = CsvFormat::mongodb_csv();
        assert_eq!(f.get_delimiter_string(), ",");
        assert_eq!(f.get_escape_character(), Some('"'));
        assert_eq!(f.get_quote_character(), Some('"'));
        assert_eq!(f.get_quote_mode(), Some(QuoteMode::Minimal));
    }

    #[test]
    fn mongodb_tsv_settings() {
        let f = CsvFormat::mongodb_tsv();
        assert_eq!(f.get_delimiter_string(), "\t");
        assert!(!f.get_skip_header_record());
        assert_eq!(f.get_quote_mode(), Some(QuoteMode::Minimal));
    }

    #[test]
    fn postgresql_csv_settings() {
        let f = CsvFormat::postgresql_csv();
        assert_eq!(f.get_delimiter_string(), ",");
        assert!(f.get_escape_character().is_none());
        assert!(!f.get_ignore_empty_lines());
        assert_eq!(f.get_null_string(), Some(""));
        assert_eq!(f.get_quote_mode(), Some(QuoteMode::AllNonNull));
        assert_eq!(f.get_record_separator(), Some("\n"));
    }

    #[test]
    fn postgresql_text_settings() {
        let f = CsvFormat::postgresql_text();
        assert_eq!(f.get_delimiter_string(), "\t");
        assert_eq!(f.get_escape_character(), Some('\\'));
        assert!(f.get_quote_character().is_none());
        assert_eq!(f.get_null_string(), Some("\\N"));
        assert_eq!(f.get_quote_mode(), Some(QuoteMode::AllNonNull));
    }

    // ── Predefined enum ───────────────────────────────────────────────────────

    #[test]
    fn predefined_all_variants_buildable() {
        let all = [
            Predefined::Default,
            Predefined::Excel,
            Predefined::InformixUnload,
            Predefined::InformixUnloadCsv,
            Predefined::MongoDbCsv,
            Predefined::MongoDbTsv,
            Predefined::MySql,
            Predefined::Oracle,
            Predefined::PostgresqlCsv,
            Predefined::PostgresqlText,
            Predefined::Rfc4180,
            Predefined::Tdf,
        ];
        for p in &all {
            let _ = p.get_format();
        }
    }

    // ── Validation ────────────────────────────────────────────────────────────

    #[test]
    fn validation_quote_equals_delimiter_is_error() {
        let result = Builder::create()
            .set_delimiter_char('"')
            .set_quote_char('"')
            .get();
        assert!(result.is_err());
        let msg = result.unwrap_err();
        assert!(msg.contains("quoteChar") || msg.contains("delimiter"));
    }

    #[test]
    fn validation_escape_equals_delimiter_is_error() {
        let result = Builder::create()
            .set_delimiter_char(',')
            .set_escape_char(',')
            .get();
        assert!(result.is_err());
    }

    #[test]
    fn validation_comment_equals_delimiter_is_error() {
        let result = Builder::create()
            .set_delimiter_char('#')
            .set_comment_marker_char('#')
            .get();
        assert!(result.is_err());
    }

    #[test]
    fn validation_quote_equals_comment_is_error() {
        let result = Builder::create()
            .set_quote_char('"')
            .set_comment_marker_char('"')
            .get();
        assert!(result.is_err());
    }

    #[test]
    fn validation_escape_equals_comment_is_error() {
        let result = Builder::create()
            .set_escape_char('#')
            .set_comment_marker_char('#')
            .get();
        assert!(result.is_err());
    }

    #[test]
    fn validation_quote_mode_none_without_escape_is_error() {
        let result = Builder::new()
            .set_delimiter_char(',')
            .set_quote(None)
            .set_quote_mode(Some(QuoteMode::None))
            .get();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("NONE"));
    }

    #[test]
    fn validation_duplicate_header_disallowed() {
        let result = Builder::create()
            .set_header(Some(vec!["a".to_string(), "b".to_string(), "a".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::Disallow)
            .get();
        assert!(result.is_err());
    }

    #[test]
    fn validation_duplicate_header_allow_all_ok() {
        let result = Builder::create()
            .set_header(Some(vec!["a".to_string(), "a".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowAll)
            .get();
        assert!(result.is_ok());
    }

    #[test]
    fn validation_duplicate_empty_header_allow_empty_ok() {
        let result = Builder::create()
            .set_header(Some(vec!["".to_string(), "".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowEmpty)
            .get();
        assert!(result.is_ok());
    }

    #[test]
    fn validation_duplicate_nonempty_header_allow_empty_is_error() {
        let result = Builder::create()
            .set_header(Some(vec!["col".to_string(), "col".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowEmpty)
            .get();
        assert!(result.is_err());
    }

    // ── Builder fluent setters ────────────────────────────────────────────────

    #[test]
    fn builder_from_format_round_trips() {
        let orig = CsvFormat::default_format();
        let copy = orig.builder().get().unwrap();
        assert_eq!(orig, copy);
    }

    #[test]
    fn builder_set_null_string_updates_quoted_null() {
        let f = Builder::create()
            .set_null_string(Some("NULL".to_string()))
            .get()
            .unwrap();
        assert_eq!(f.get_null_string(), Some("NULL"));
        assert_eq!(f.quoted_null_string.as_deref(), Some("\"NULL\""));
    }

    #[test]
    fn builder_set_comment_marker_rejects_line_break() {
        let result = std::panic::catch_unwind(|| {
            Builder::create().set_comment_marker(Some('\n'))
        });
        assert!(result.is_err());
    }

    #[test]
    fn builder_set_delimiter_rejects_line_break() {
        let result = std::panic::catch_unwind(|| {
            Builder::create().set_delimiter_char('\n')
        });
        assert!(result.is_err());
    }

    #[test]
    fn builder_set_quote_rejects_line_break() {
        let result = std::panic::catch_unwind(|| {
            Builder::create().set_quote_char('\r')
        });
        assert!(result.is_err());
    }

    // ── format_values / print_value ───────────────────────────────────────────

    #[test]
    fn format_values_simple() {
        let f = CsvFormat::default_format();
        let s = f.format_values(&["a", "b", "c"]).unwrap();
        assert_eq!(s, "a,b,c");
    }

    #[test]
    fn format_values_quotes_when_needed() {
        let f = CsvFormat::default_format();
        let s = f.format_values(&["hello, world", "b"]).unwrap();
        assert_eq!(s, "\"hello, world\",b");
    }

    #[test]
    fn format_values_quotes_with_embedded_quote() {
        let f = CsvFormat::default_format();
        let s = f.format_values(&["say \"hi\""]).unwrap();
        assert_eq!(s, "\"say \"\"hi\"\"\"");
    }

    #[test]
    fn format_values_quotes_value_with_newline() {
        let f = CsvFormat::default_format();
        let s = f.format_values(&["line1\nline2"]).unwrap();
        assert_eq!(s, "\"line1\nline2\"");
    }

    #[test]
    fn format_values_empty_first_field_quoted() {
        let f = CsvFormat::default_format();
        let s = f.format_values(&["", "b"]).unwrap();
        assert_eq!(s, "\"\",b");
    }

    #[test]
    fn format_values_quote_mode_all() {
        let f = Builder::create()
            .set_quote_mode(Some(QuoteMode::All))
            .get()
            .unwrap();
        let s = f.format_values(&["a", "b"]).unwrap();
        assert_eq!(s, "\"a\",\"b\"");
    }

    #[test]
    fn format_values_trim() {
        let f = Builder::create()
            .set_trim(true)
            .get()
            .unwrap();
        let s = f.format_values(&["  hello  ", "  world  "]).unwrap();
        assert_eq!(s, "hello,world");
    }

    #[test]
    fn format_values_tab_delimiter() {
        let f = CsvFormat::tdf();
        let s = f.format_values(&["a", "b", "c"]).unwrap();
        assert_eq!(s, "a\tb\tc");
    }

    #[test]
    fn print_record_appends_separator() {
        let f = CsvFormat::default_format();
        let mut buf = Vec::new();
        f.print_record(&mut buf, &["a", "b"]).unwrap();
        assert_eq!(buf, b"a,b\r\n");
    }

    #[test]
    fn println_adds_trailing_delimiter_and_separator() {
        let f = Builder::create()
            .set_trailing_delimiter(true)
            .get()
            .unwrap();
        let mut buf = Vec::new();
        f.println(&mut buf).unwrap();
        assert_eq!(buf, b",\r\n");
    }

    #[test]
    fn print_value_with_escapes_no_quote() {
        let f = Builder::new()
            .set_delimiter_char(',')
            .set_escape_char('\\')
            .set_quote(None)
            .get()
            .unwrap();
        let mut buf = Vec::new();
        f.print_value("a,b", &mut buf, true).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), "a\\,b");
    }

    #[test]
    fn print_value_escape_newline() {
        let f = Builder::new()
            .set_delimiter_char(',')
            .set_escape_char('\\')
            .set_quote(None)
            .get()
            .unwrap();
        let mut buf = Vec::new();
        f.print_value("a\nb", &mut buf, true).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), "a\\nb");
    }

    #[test]
    fn format_null_uses_null_string() {
        let f = Builder::create()
            .set_null_string(Some("\\N".to_string()))
            .get()
            .unwrap();
        let mut buf = Vec::new();
        f.print_null(&mut buf, true).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), "\\N");
    }

    #[test]
    fn format_null_all_mode_uses_quoted_null_string() {
        let f = Builder::create()
            .set_null_string(Some("NULL".to_string()))
            .set_quote_mode(Some(QuoteMode::All))
            .get()
            .unwrap();
        let mut buf = Vec::new();
        f.print_null(&mut buf, true).unwrap();
        // QuoteMode::All → quotedNullString is pre-formatted as "NULL" (with surrounding quotes)
        // so it is written literally without additional quoting
        assert_eq!(String::from_utf8(buf).unwrap(), "\"NULL\"");
    }

    // ── use_max_rows ──────────────────────────────────────────────────────────

    #[test]
    fn use_max_rows_false_when_zero() {
        let f = CsvFormat::default_format();
        assert!(!f.use_max_rows());
        assert!(f.use_row(1_000_000));
    }

    #[test]
    fn use_max_rows_limits_rows() {
        let f = Builder::create().set_max_rows(5).get().unwrap();
        assert!(f.use_max_rows());
        assert!(f.use_row(5));
        assert!(!f.use_row(6));
    }

    // ── is_* predicates ───────────────────────────────────────────────────────

    #[test]
    fn is_predicates() {
        let f = Builder::create()
            .set_escape_char('\\')
            .set_comment_marker_char('#')
            .set_null_string(Some("NULL".to_string()))
            .get()
            .unwrap();
        assert!(f.is_comment_marker_set());
        assert!(f.is_escape_character_set());
        assert!(f.is_null_string_set());
        assert!(f.is_quote_character_set());
    }

    // ── Display ───────────────────────────────────────────────────────────────

    #[test]
    fn display_contains_delimiter() {
        let f = CsvFormat::default_format();
        let s = f.to_string();
        assert!(s.contains("Delimiter=<,>"));
    }

    #[test]
    fn display_shows_quote_char() {
        let f = CsvFormat::default_format();
        let s = f.to_string();
        assert!(s.contains("QuoteChar=<\">"));
    }

    // ── PartialEq ─────────────────────────────────────────────────────────────

    #[test]
    fn eq_same_formats() {
        let a = CsvFormat::default_format();
        let b = CsvFormat::default_format();
        assert_eq!(a, b);
    }

    #[test]
    fn neq_different_delimiter() {
        let a = CsvFormat::default_format();
        let b = a.builder().set_delimiter_char(';').get().unwrap();
        assert_ne!(a, b);
    }

    // ── new_format helper ─────────────────────────────────────────────────────

    #[test]
    fn new_format_sets_only_delimiter() {
        let f = CsvFormat::new_format(',').unwrap();
        assert_eq!(f.get_delimiter_string(), ",");
        assert!(f.get_quote_character().is_none());
    }

    #[test]
    fn new_format_rejects_line_break() {
        let result = std::panic::catch_unwind(|| CsvFormat::new_format('\n'));
        assert!(result.is_err());
    }

    // ── parse / print convenience methods ────────────────────────────────────

    #[test]
    fn parse_convenience_creates_parser() {
        let fmt = CsvFormat::default_format();
        let input = Cursor::new("a,b,c\r\n1,2,3\r\n".as_bytes().to_vec());
        let mut parser = fmt.parse(input).unwrap();
        let rec1 = parser.next_record().unwrap().unwrap();
        assert_eq!(rec1.values(), &["a", "b", "c"]);
        let rec2 = parser.next_record().unwrap().unwrap();
        assert_eq!(rec2.values(), &["1", "2", "3"]);
        assert!(parser.next_record().unwrap().is_none());
    }

    #[test]
    fn print_convenience_creates_printer() {
        let fmt = CsvFormat::default_format();
        let buf: Vec<u8> = Vec::new();
        let mut printer = fmt.print(buf).unwrap();
        printer.print_record(["a", "b", "c"]).unwrap();
        let out = printer.into_inner();
        assert_eq!(String::from_utf8(out).unwrap(), "a,b,c\r\n");
    }

    // ── Predefined format output tests (golden runner: predefined-parity) ────

    #[test]
    fn test_predefined_formats_delimiter_and_separator() {
        // Default: comma delimiter, CRLF record separator, quote char "
        let default = CsvFormat::default_format();
        assert_eq!(default.get_delimiter_string(), ",");
        assert_eq!(default.get_record_separator(), Some("\r\n"));
        assert_eq!(default.get_quote_character(), Some('"'));

        // RFC4180: same as default but does NOT ignore empty lines
        let rfc = CsvFormat::rfc4180();
        assert!(!rfc.get_ignore_empty_lines());
        assert_eq!(rfc.get_delimiter_string(), ",");

        // TDF: tab delimiter
        let tdf = CsvFormat::tdf();
        assert_eq!(tdf.get_delimiter_string(), "\t");
        assert!(tdf.get_ignore_surrounding_spaces());

        // MySQL: tab delimiter, backslash escape, LF separator, no quote, null=\N
        let mysql = CsvFormat::mysql();
        assert_eq!(mysql.get_delimiter_string(), "\t");
        assert_eq!(mysql.get_escape_character(), Some('\\'));
        assert!(mysql.get_quote_character().is_none());
        assert_eq!(mysql.get_record_separator(), Some("\n"));
        assert_eq!(mysql.get_null_string(), Some("\\N"));

        // Excel: comma, no ignore empty lines, allow missing col names
        let excel = CsvFormat::excel();
        assert_eq!(excel.get_delimiter_string(), ",");
        assert!(!excel.get_ignore_empty_lines());
        assert!(excel.get_allow_missing_column_names());
    }

    #[test]
    fn test_predefined_formats_output() {
        // Default format: simple values, Minimal quoting
        let fmt = CsvFormat::default_format();
        let mut buf: Vec<u8> = Vec::new();
        fmt.print_record(&mut buf, &["hello", "world"]).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), "hello,world\r\n");

        // TDF: tab-separated
        let tdf = CsvFormat::tdf();
        let mut buf2: Vec<u8> = Vec::new();
        tdf.print_record(&mut buf2, &["a", "b", "c"]).unwrap();
        assert_eq!(String::from_utf8(buf2).unwrap(), "a\tb\tc\r\n");

        // RFC4180: comma, CRLF
        let rfc = CsvFormat::rfc4180();
        let mut buf3: Vec<u8> = Vec::new();
        rfc.print_record(&mut buf3, &["x", "y"]).unwrap();
        assert_eq!(String::from_utf8(buf3).unwrap(), "x,y\r\n");
    }

    #[test]
    fn test_predefined_mysql_escape_mode() {
        // MySQL uses escape mode: LF → \n, CR → \r (two chars, not literal byte)
        let mysql = CsvFormat::mysql();
        let s = mysql.format_values(&["line1\nline2"]).unwrap();
        // The escape char is backslash; LF is escaped as \n (two chars: \ + n)
        assert_eq!(s, "line1\\nline2");

        let s2 = mysql.format_values(&["col1\r\ncol2"]).unwrap();
        assert_eq!(s2, "col1\\r\\ncol2");
    }

    #[test]
    fn test_predefined_postgresql_text_escape_mode() {
        // PostgreSQL text uses backslash escape, no quoting
        let pg = CsvFormat::postgresql_text();
        assert_eq!(pg.get_escape_character(), Some('\\'));
        assert!(pg.get_quote_character().is_none());
        // Tab is the delimiter; a backslash escape is prepended to the literal tab character
        // Input: "tab" + TAB + "here" → output: "tab" + '\' + TAB + "here"
        let input = "tab\there"; // tab + TAB + here
        let s = pg.format_values(&[input]).unwrap();
        assert_eq!(s.len(), input.len() + 1); // one extra backslash
        assert!(s.starts_with("tab\\"));
        assert!(s.ends_with("\there")); // \t is literal TAB here
    }

    // ── Quoting-mode tests (golden runner: quoting-parity) ───────────────────

    #[test]
    fn test_quoting_modes_all() {
        let fmt = Builder::create()
            .set_quote_mode(Some(QuoteMode::All))
            .get()
            .unwrap();
        let s = fmt.format_values(&["a", "b", "123"]).unwrap();
        assert_eq!(s, "\"a\",\"b\",\"123\"");
    }

    #[test]
    fn test_quoting_modes_minimal() {
        let fmt = Builder::create()
            .set_quote_mode(Some(QuoteMode::Minimal))
            .get()
            .unwrap();
        // No special chars → no quotes
        let s = fmt.format_values(&["plain", "text"]).unwrap();
        assert_eq!(s, "plain,text");
        // Delimiter in value → quoted
        let s2 = fmt.format_values(&["a,b"]).unwrap();
        assert_eq!(s2, "\"a,b\"");
    }

    #[test]
    fn test_quoting_modes_minimal_empty_first_field() {
        // MINIMAL: empty first field should be quoted (it's the first field)
        let fmt = CsvFormat::default_format();
        let s = fmt.format_values(&[""]).unwrap();
        assert_eq!(s, "\"\"");
        // Empty non-first field is not quoted
        let s2 = fmt.format_values(&["a", ""]).unwrap();
        assert_eq!(s2, "a,");
    }

    #[test]
    fn test_quoting_modes_all_non_null() {
        let fmt = Builder::create()
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .get()
            .unwrap();
        let s = fmt.format_values(&["a", "b"]).unwrap();
        assert_eq!(s, "\"a\",\"b\"");
    }

    #[test]
    fn test_quoting_modes_non_numeric() {
        // NON_NUMERIC: in our Rust impl, all &str values are quoted (treated as non-numeric)
        let fmt = Builder::create()
            .set_quote_mode(Some(QuoteMode::NonNumeric))
            .get()
            .unwrap();
        let s = fmt.format_values(&["hello", "world"]).unwrap();
        assert_eq!(s, "\"hello\",\"world\"");
    }

    #[test]
    fn test_quoting_modes_none_uses_escape() {
        let fmt = Builder::new()
            .set_delimiter_char(',')
            .set_escape_char('\\')
            .set_quote(None)
            .set_quote_mode(Some(QuoteMode::None))
            .get()
            .unwrap();
        let s = fmt.format_values(&["a,b", "c"]).unwrap();
        assert_eq!(s, "a\\,b,c");
    }

    #[test]
    fn test_quoting_escape_special_chars() {
        let fmt = Builder::new()
            .set_delimiter_char(',')
            .set_escape_char('\\')
            .set_quote(None)
            .get()
            .unwrap();
        // LF → \n (two chars), CR → \r (two chars)
        let mut buf: Vec<u8> = Vec::new();
        fmt.print_value("a\nb", &mut buf, true).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), "a\\nb");

        let mut buf2: Vec<u8> = Vec::new();
        fmt.print_value("a\rb", &mut buf2, true).unwrap();
        assert_eq!(String::from_utf8(buf2).unwrap(), "a\\rb");
    }

    // ── Header handling tests (golden runner: header-parity) ─────────────────

    #[test]
    fn test_header_handling_defined_header() {
        let fmt = Builder::create()
            .set_header(Some(vec!["name".to_string(), "age".to_string()]))
            .get()
            .unwrap();
        let mut buf: Vec<u8> = Vec::new();
        {
            let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
            printer.print_record(["Alice", "30"]).unwrap();
        }
        let s = String::from_utf8(buf).unwrap();
        // Header is printed first, then the data record
        assert!(s.starts_with("name,age\r\n"));
        assert!(s.contains("Alice,30\r\n"));
    }

    #[test]
    fn test_header_handling_skip_header_record() {
        let fmt = Builder::create()
            .set_header(Some(vec!["id".to_string(), "val".to_string()]))
            .set_skip_header_record(true)
            .get()
            .unwrap();
        let mut buf: Vec<u8> = Vec::new();
        {
            let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
            printer.print_record(["1", "foo"]).unwrap();
        }
        let s = String::from_utf8(buf).unwrap();
        // skip_header_record = true means we do NOT print the header
        assert_eq!(s, "1,foo\r\n");
    }

    #[test]
    fn test_header_handling_parse_with_header() {
        // Parser with empty header list reads header from first record
        let fmt = Builder::create()
            .set_header(Some(vec![]))
            .get()
            .unwrap();
        let input = Cursor::new("name,age\r\nAlice,30\r\n".as_bytes().to_vec());
        let mut parser = fmt.parse(input).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.get_name("name").unwrap(), "Alice");
        assert_eq!(rec.get_name("age").unwrap(), "30");
    }

    #[test]
    fn test_header_handling_parse_explicit_header() {
        // Parser with explicit headers
        let fmt = Builder::create()
            .set_header(Some(vec!["x".to_string(), "y".to_string()]))
            .get()
            .unwrap();
        let input = Cursor::new("1,2\r\n3,4\r\n".as_bytes().to_vec());
        let mut parser = fmt.parse(input).unwrap();
        let rec1 = parser.next_record().unwrap().unwrap();
        assert_eq!(rec1.get_name("x").unwrap(), "1");
        assert_eq!(rec1.get_name("y").unwrap(), "2");
    }

    // ── Round-trip tests (golden runner: roundtrip-parity) ───────────────────

    #[test]
    fn test_roundtrip_basic() {
        let fmt = CsvFormat::default_format();
        let input = "a,b,c\r\n1,2,3\r\n";
        let cursor = Cursor::new(input.as_bytes().to_vec());
        let mut parser = fmt.parse(cursor).unwrap();
        let records = parser.get_records().unwrap();

        let mut out: Vec<u8> = Vec::new();
        let mut printer = fmt.print(&mut out).unwrap();
        for rec in &records {
            printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
        }
        drop(printer);
        assert_eq!(String::from_utf8(out).unwrap(), input);
    }

    #[test]
    fn test_roundtrip_with_quotes() {
        let fmt = CsvFormat::default_format();
        let input = "\"hello, world\",foo\r\n\"say \"\"hi\"\"\",bar\r\n";
        let cursor = Cursor::new(input.as_bytes().to_vec());
        let mut parser = fmt.parse(cursor).unwrap();
        let records = parser.get_records().unwrap();

        // Verify parsed values are unquoted
        assert_eq!(records[0].values(), &["hello, world", "foo"]);
        assert_eq!(records[1].values(), &["say \"hi\"", "bar"]);

        // Re-print and compare
        let mut out: Vec<u8> = Vec::new();
        let mut printer = fmt.print(&mut out).unwrap();
        for rec in &records {
            printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
        }
        drop(printer);
        assert_eq!(String::from_utf8(out).unwrap(), input);
    }

    #[test]
    fn test_roundtrip_with_newlines_in_fields() {
        let fmt = CsvFormat::default_format();
        let input = "\"line1\nline2\",end\r\n";
        let cursor = Cursor::new(input.as_bytes().to_vec());
        let mut parser = fmt.parse(cursor).unwrap();
        let records = parser.get_records().unwrap();

        assert_eq!(records[0].get(0).unwrap(), "line1\nline2");
        assert_eq!(records[0].get(1).unwrap(), "end");

        let mut out: Vec<u8> = Vec::new();
        let mut printer = fmt.print(&mut out).unwrap();
        for rec in &records {
            printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
        }
        drop(printer);
        assert_eq!(String::from_utf8(out).unwrap(), input);
    }

    #[test]
    fn test_roundtrip_rfc4180() {
        let fmt = CsvFormat::rfc4180();
        let input = "a,b\r\n\"c,d\",e\r\n";
        let cursor = Cursor::new(input.as_bytes().to_vec());
        let mut parser = fmt.parse(cursor).unwrap();
        let records = parser.get_records().unwrap();
        assert_eq!(records[0].values(), &["a", "b"]);
        assert_eq!(records[1].values(), &["c,d", "e"]);

        let mut out: Vec<u8> = Vec::new();
        let mut printer = fmt.print(&mut out).unwrap();
        for rec in &records {
            printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
        }
        drop(printer);
        assert_eq!(String::from_utf8(out).unwrap(), input);
    }

    #[test]
    fn test_roundtrip_tdf() {
        let fmt = CsvFormat::tdf();
        let input = "a\tb\tc\r\n1\t2\t3\r\n";
        let cursor = Cursor::new(input.as_bytes().to_vec());
        let mut parser = fmt.parse(cursor).unwrap();
        let records = parser.get_records().unwrap();
        assert_eq!(records[0].values(), &["a", "b", "c"]);
        assert_eq!(records[1].values(), &["1", "2", "3"]);

        let mut out: Vec<u8> = Vec::new();
        let mut printer = fmt.print(&mut out).unwrap();
        for rec in &records {
            printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
        }
        drop(printer);
        assert_eq!(String::from_utf8(out).unwrap(), input);
    }
}
