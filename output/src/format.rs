// Port of CSVFormat.java

use std::collections::HashSet;
use std::fmt;

use crate::constants;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;

/// Immutable configuration for a CSV format.
#[derive(Debug, Clone)]
pub struct CsvFormat {
    pub(crate) delimiter: String,
    pub(crate) quote_character: Option<char>,
    pub(crate) escape_character: Option<char>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) record_separator: Option<String>,
    pub(crate) null_string: Option<String>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) duplicate_header_mode: DuplicateHeaderMode,
    pub(crate) headers: Option<Vec<Option<String>>>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) auto_flush: bool,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) skip_header_record: bool,
    pub(crate) lenient_eof: bool,
    pub(crate) trailing_data: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trim: bool,
    pub(crate) max_rows: i64,
    /// Cached: quote_character + null_string + quote_character
    pub(crate) quoted_null_string: Option<String>,
}

impl PartialEq for CsvFormat {
    fn eq(&self, other: &Self) -> bool {
        self.delimiter == other.delimiter
            && self.quote_character == other.quote_character
            && self.escape_character == other.escape_character
            && self.comment_marker == other.comment_marker
            && self.record_separator == other.record_separator
            && self.null_string == other.null_string
            && self.quote_mode == other.quote_mode
            && self.duplicate_header_mode == other.duplicate_header_mode
            && self.headers == other.headers
            && self.header_comments == other.header_comments
            && self.allow_missing_column_names == other.allow_missing_column_names
            && self.auto_flush == other.auto_flush
            && self.ignore_empty_lines == other.ignore_empty_lines
            && self.ignore_header_case == other.ignore_header_case
            && self.ignore_surrounding_spaces == other.ignore_surrounding_spaces
            && self.skip_header_record == other.skip_header_record
            && self.lenient_eof == other.lenient_eof
            && self.trailing_data == other.trailing_data
            && self.trailing_delimiter == other.trailing_delimiter
            && self.trim == other.trim
            && self.max_rows == other.max_rows
    }
}

impl Eq for CsvFormat {}

fn contains_line_break(s: &str) -> bool {
    s.contains('\r') || s.contains('\n')
}

fn is_line_break(c: char) -> bool {
    c == '\r' || c == '\n'
}

fn is_trim_char(c: char) -> bool {
    c <= ' '
}

fn is_blank(s: &str) -> bool {
    s.trim().is_empty()
}

/// Builder for CsvFormat.
pub struct Builder {
    delimiter: String,
    quote_character: Option<char>,
    escape_character: Option<char>,
    comment_marker: Option<char>,
    record_separator: Option<String>,
    null_string: Option<String>,
    quote_mode: Option<QuoteMode>,
    duplicate_header_mode: DuplicateHeaderMode,
    headers: Option<Vec<Option<String>>>,
    header_comments: Option<Vec<String>>,
    allow_missing_column_names: bool,
    auto_flush: bool,
    ignore_empty_lines: bool,
    ignore_header_case: bool,
    ignore_surrounding_spaces: bool,
    skip_header_record: bool,
    lenient_eof: bool,
    trailing_data: bool,
    trailing_delimiter: bool,
    trim: bool,
    max_rows: i64,
}

impl Builder {
    /// Create the default builder (like CSVFormat.Builder.create()).
    pub fn create() -> Self {
        Builder {
            delimiter: constants::COMMA.to_string(),
            quote_character: Some(constants::DOUBLE_QUOTE_CHAR),
            escape_character: None,
            comment_marker: None,
            record_separator: Some(constants::CRLF.to_string()),
            null_string: None,
            quote_mode: None,
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            headers: None,
            header_comments: None,
            allow_missing_column_names: false,
            auto_flush: false,
            ignore_empty_lines: true,
            ignore_header_case: false,
            ignore_surrounding_spaces: false,
            skip_header_record: false,
            lenient_eof: false,
            trailing_data: false,
            trailing_delimiter: false,
            trim: false,
            max_rows: 0,
        }
    }

    /// Create a builder from an existing CsvFormat.
    pub fn create_from(fmt: &CsvFormat) -> Self {
        Builder {
            delimiter: fmt.delimiter.clone(),
            quote_character: fmt.quote_character,
            escape_character: fmt.escape_character,
            comment_marker: fmt.comment_marker,
            record_separator: fmt.record_separator.clone(),
            null_string: fmt.null_string.clone(),
            quote_mode: fmt.quote_mode,
            duplicate_header_mode: fmt.duplicate_header_mode,
            headers: fmt.headers.clone(),
            header_comments: fmt.header_comments.clone(),
            allow_missing_column_names: fmt.allow_missing_column_names,
            auto_flush: fmt.auto_flush,
            ignore_empty_lines: fmt.ignore_empty_lines,
            ignore_header_case: fmt.ignore_header_case,
            ignore_surrounding_spaces: fmt.ignore_surrounding_spaces,
            skip_header_record: fmt.skip_header_record,
            lenient_eof: fmt.lenient_eof,
            trailing_data: fmt.trailing_data,
            trailing_delimiter: fmt.trailing_delimiter,
            trim: fmt.trim,
            max_rows: fmt.max_rows,
        }
    }

    /// Build the CsvFormat, running validation.
    pub fn build(self) -> Result<CsvFormat, CsvError> {
        let quoted_null_string = match (self.quote_character, &self.null_string) {
            (Some(q), Some(ns)) => Some(format!("{}{}{}", q, ns, q)),
            _ => None,
        };
        let fmt = CsvFormat {
            delimiter: self.delimiter,
            quote_character: self.quote_character,
            escape_character: self.escape_character,
            comment_marker: self.comment_marker,
            record_separator: self.record_separator,
            null_string: self.null_string,
            quote_mode: self.quote_mode,
            duplicate_header_mode: self.duplicate_header_mode,
            headers: self.headers,
            header_comments: self.header_comments,
            allow_missing_column_names: self.allow_missing_column_names,
            auto_flush: self.auto_flush,
            ignore_empty_lines: self.ignore_empty_lines,
            ignore_header_case: self.ignore_header_case,
            ignore_surrounding_spaces: self.ignore_surrounding_spaces,
            skip_header_record: self.skip_header_record,
            lenient_eof: self.lenient_eof,
            trailing_data: self.trailing_data,
            trailing_delimiter: self.trailing_delimiter,
            trim: self.trim,
            max_rows: self.max_rows,
            quoted_null_string,
        };
        fmt.validate()?;
        Ok(fmt)
    }

    // --- Setters ---

    pub fn set_delimiter_char(mut self, d: char) -> Self {
        self.delimiter = d.to_string();
        self
    }

    pub fn set_delimiter(mut self, d: &str) -> Self {
        assert!(!d.is_empty(), "The delimiter cannot be empty");
        assert!(!contains_line_break(d), "The delimiter cannot be a line break");
        self.delimiter = d.to_string();
        self
    }

    pub fn set_quote(mut self, q: Option<char>) -> Self {
        if let Some(c) = q {
            assert!(!is_line_break(c), "The quote character cannot be a line break");
        }
        self.quote_character = q;
        self
    }

    pub fn set_escape(mut self, e: Option<char>) -> Self {
        if let Some(c) = e {
            assert!(!is_line_break(c), "The escape character cannot be a line break");
        }
        self.escape_character = e;
        self
    }

    pub fn set_comment_marker(mut self, c: Option<char>) -> Self {
        if let Some(ch) = c {
            assert!(!is_line_break(ch), "The comment start marker character cannot be a line break");
        }
        self.comment_marker = c;
        self
    }

    pub fn set_record_separator(mut self, sep: Option<&str>) -> Self {
        self.record_separator = sep.map(|s| s.to_string());
        self
    }

    pub fn set_record_separator_char(mut self, sep: char) -> Self {
        self.record_separator = Some(sep.to_string());
        self
    }

    pub fn set_null_string(mut self, ns: Option<&str>) -> Self {
        self.null_string = ns.map(|s| s.to_string());
        self
    }

    pub fn set_quote_mode(mut self, qm: Option<QuoteMode>) -> Self {
        self.quote_mode = qm;
        self
    }

    pub fn set_duplicate_header_mode(mut self, m: DuplicateHeaderMode) -> Self {
        self.duplicate_header_mode = m;
        self
    }

    pub fn set_headers(mut self, h: Option<Vec<Option<String>>>) -> Self {
        self.headers = h;
        self
    }

    pub fn set_header_comments(mut self, hc: Option<Vec<String>>) -> Self {
        self.header_comments = hc;
        self
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v;
        self
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.auto_flush = v;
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

    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.skip_header_record = v;
        self
    }

    pub fn set_lenient_eof(mut self, v: bool) -> Self {
        self.lenient_eof = v;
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

    pub fn set_max_rows(mut self, v: i64) -> Self {
        self.max_rows = v;
        self
    }
}

// ---- Predefined formats ----

fn make_default() -> CsvFormat {
    Builder::create()
        .build()
        .expect("DEFAULT format should be valid")
}

/// Standard CSV (DEFAULT).
pub fn default_format() -> CsvFormat {
    make_default()
}

/// RFC 4180.
pub fn rfc4180() -> CsvFormat {
    Builder::create_from(&make_default())
        .set_ignore_empty_lines(false)
        .build()
        .expect("RFC4180 should be valid")
}

/// Microsoft Excel.
pub fn excel() -> CsvFormat {
    Builder::create_from(&make_default())
        .set_ignore_empty_lines(false)
        .set_allow_missing_column_names(true)
        .set_trailing_data(true)
        .set_lenient_eof(true)
        .build()
        .expect("EXCEL should be valid")
}

/// Tab-delimited format.
pub fn tdf() -> CsvFormat {
    Builder::create_from(&make_default())
        .set_delimiter_char(constants::TAB)
        .set_ignore_surrounding_spaces(true)
        .build()
        .expect("TDF should be valid")
}

/// MySQL format.
pub fn mysql() -> CsvFormat {
    Builder::create_from(&make_default())
        .set_delimiter_char(constants::TAB)
        .set_escape(Some(constants::BACKSLASH))
        .set_ignore_empty_lines(false)
        .set_quote(None)
        .set_record_separator_char(constants::LF)
        .set_null_string(Some(constants::SQL_NULL_STRING))
        .set_quote_mode(Some(QuoteMode::AllNonNull))
        .build()
        .expect("MYSQL should be valid")
}

/// Oracle format.
pub fn oracle() -> CsvFormat {
    // On Linux, System.lineSeparator() == "\n"
    Builder::create_from(&make_default())
        .set_delimiter_char(constants::COMMA.chars().next().unwrap())
        .set_escape(Some(constants::BACKSLASH))
        .set_ignore_empty_lines(false)
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_null_string(Some(constants::SQL_NULL_STRING))
        .set_trim(true)
        .set_record_separator_char(constants::LF)
        .set_quote_mode(Some(QuoteMode::Minimal))
        .build()
        .expect("ORACLE should be valid")
}

/// PostgreSQL CSV format.
pub fn postgresql_csv() -> CsvFormat {
    Builder::create_from(&make_default())
        .set_delimiter_char(constants::COMMA.chars().next().unwrap())
        .set_escape(None)
        .set_ignore_empty_lines(false)
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_record_separator_char(constants::LF)
        .set_null_string(Some(constants::EMPTY))
        .set_quote_mode(Some(QuoteMode::AllNonNull))
        .build()
        .expect("POSTGRESQL_CSV should be valid")
}

/// PostgreSQL Text format.
pub fn postgresql_text() -> CsvFormat {
    Builder::create_from(&make_default())
        .set_delimiter_char(constants::TAB)
        .set_escape(Some(constants::BACKSLASH))
        .set_ignore_empty_lines(false)
        .set_quote(None)
        .set_record_separator_char(constants::LF)
        .set_null_string(Some(constants::SQL_NULL_STRING))
        .set_quote_mode(Some(QuoteMode::AllNonNull))
        .build()
        .expect("POSTGRESQL_TEXT should be valid")
}

/// Informix Unload.
pub fn informix_unload() -> CsvFormat {
    Builder::create_from(&make_default())
        .set_delimiter_char(constants::PIPE)
        .set_escape(Some(constants::BACKSLASH))
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_record_separator_char(constants::LF)
        .build()
        .expect("INFORMIX_UNLOAD should be valid")
}

/// Informix Unload CSV.
pub fn informix_unload_csv() -> CsvFormat {
    Builder::create_from(&make_default())
        .set_delimiter_char(constants::COMMA.chars().next().unwrap())
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_record_separator_char(constants::LF)
        .build()
        .expect("INFORMIX_UNLOAD_CSV should be valid")
}

/// MongoDB CSV.
pub fn mongodb_csv() -> CsvFormat {
    Builder::create_from(&make_default())
        .set_delimiter_char(constants::COMMA.chars().next().unwrap())
        .set_escape(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_quote_mode(Some(QuoteMode::Minimal))
        .build()
        .expect("MONGODB_CSV should be valid")
}

/// MongoDB TSV.
pub fn mongodb_tsv() -> CsvFormat {
    Builder::create_from(&make_default())
        .set_delimiter_char(constants::TAB)
        .set_escape(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_quote_mode(Some(QuoteMode::Minimal))
        .set_skip_header_record(false)
        .build()
        .expect("MONGODB_TSV should be valid")
}

// ---- CsvFormat implementation ----

impl CsvFormat {
    // --- Predefined format accessors (static-style) ---
    pub fn default_format() -> CsvFormat { default_format() }
    pub fn rfc4180() -> CsvFormat { rfc4180() }
    pub fn excel() -> CsvFormat { excel() }
    pub fn tdf() -> CsvFormat { tdf() }
    pub fn mysql() -> CsvFormat { mysql() }
    pub fn oracle() -> CsvFormat { oracle() }
    pub fn postgresql_csv() -> CsvFormat { postgresql_csv() }
    pub fn postgresql_text() -> CsvFormat { postgresql_text() }
    pub fn informix_unload() -> CsvFormat { informix_unload() }
    pub fn informix_unload_csv() -> CsvFormat { informix_unload_csv() }
    pub fn mongodb_csv() -> CsvFormat { mongodb_csv() }
    pub fn mongodb_tsv() -> CsvFormat { mongodb_tsv() }

    /// Return a Builder pre-populated from this format.
    pub fn builder(&self) -> Builder {
        Builder::create_from(self)
    }

    // --- Getters ---

    pub fn get_delimiter(&self) -> char {
        self.delimiter.chars().next().unwrap()
    }

    pub fn get_delimiter_string(&self) -> &str {
        &self.delimiter
    }

    pub fn get_delimiter_char_array(&self) -> Vec<char> {
        self.delimiter.chars().collect()
    }

    pub fn get_quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn get_escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn get_escape_char(&self) -> char {
        self.escape_character.unwrap_or('\0')
    }

    pub fn get_comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn get_record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn get_null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn get_quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn get_duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    pub fn get_header(&self) -> Option<Vec<Option<String>>> {
        self.headers.clone()
    }

    pub fn get_header_comments(&self) -> Option<Vec<String>> {
        self.header_comments.clone()
    }

    pub fn get_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn get_auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn get_ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn get_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn get_ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn get_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn get_lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn get_trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn get_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn get_trim(&self) -> bool {
        self.trim
    }

    pub fn get_max_rows(&self) -> i64 {
        self.max_rows
    }

    // --- Predicates ---

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn use_max_rows(&self) -> bool {
        self.max_rows > 0
    }

    pub fn use_row(&self, row_num: i64) -> bool {
        !self.use_max_rows() || row_num <= self.max_rows
    }

    // --- Validation ---

    pub fn validate(&self) -> Result<(), CsvError> {
        let delim = &self.delimiter;

        if let Some(q) = self.quote_character {
            if delim.contains(q) {
                return Err(CsvError::IllegalArgument(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    q
                )));
            }
        }
        if let Some(e) = self.escape_character {
            if delim.contains(e) {
                return Err(CsvError::IllegalArgument(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    e
                )));
            }
        }
        if let Some(c) = self.comment_marker {
            if delim.contains(c) {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    c
                )));
            }
        }
        if let (Some(q), Some(c)) = (self.quote_character, self.comment_marker) {
            if q == c {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    c
                )));
            }
        }
        if let (Some(e), Some(c)) = (self.escape_character, self.comment_marker) {
            if e == c {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    c
                )));
            }
        }
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::None_) {
            return Err(CsvError::IllegalArgument(
                "Quote mode set to NONE but no escape character is set".to_string(),
            ));
        }

        // Validate headers for duplicates
        if let Some(headers) = &self.headers {
            if self.duplicate_header_mode != DuplicateHeaderMode::AllowAll {
                let mut seen: HashSet<String> = HashSet::new();
                let empty_dups_allowed = self.duplicate_header_mode == DuplicateHeaderMode::AllowEmpty;
                for header in headers {
                    let h_str: &str = header.as_deref().unwrap_or("");
                    let blank = is_blank(h_str);
                    let key = if blank { "".to_string() } else { h_str.to_string() };
                    let contains = !seen.insert(key.clone());
                    if contains && !(blank && empty_dups_allowed) {
                        return Err(CsvError::IllegalArgument(format!(
                            "The header contains a duplicate name: \"{}\" in {:?}. \
                             If this is valid then use CsvFormat::Builder::set_duplicate_header_mode().",
                            h_str,
                            headers
                        )));
                    }
                }
            }
        }

        Ok(())
    }

    // --- format() and print helpers ---

    /// Format the given values as a single CSV record string (no trailing record separator).
    pub fn format(&self, values: &[&str]) -> String {
        let mut buf = String::new();
        for (i, v) in values.iter().enumerate() {
            if i > 0 {
                buf.push_str(&self.delimiter);
            }
            self.print_value(v, &mut buf, i == 0);
        }
        buf
    }

    /// Format the given optional values as a single CSV record string.
    pub fn format_opt(&self, values: &[Option<&str>]) -> String {
        let mut buf = String::new();
        for (i, v) in values.iter().enumerate() {
            if i > 0 {
                buf.push_str(&self.delimiter);
            }
            match v {
                None => self.print_null_value(&mut buf),
                Some(s) => self.print_value(s, &mut buf, i == 0),
            }
        }
        buf
    }

    /// Write the record separator (and optional trailing delimiter) to the appendable.
    pub fn println(&self, out: &mut dyn fmt::Write) -> fmt::Result {
        if self.trailing_delimiter {
            out.write_str(&self.delimiter)?;
        }
        if let Some(sep) = &self.record_separator {
            out.write_str(sep)?;
        }
        Ok(())
    }

    /// Print a single value to the buffer, applying quoting/escaping as needed.
    /// `new_record` is true if this is the first value on the line.
    pub fn print_value(&self, value: &str, buf: &mut String, new_record: bool) {
        let v: &str = if self.trim { value.trim() } else { value };
        if self.quote_character.is_some() {
            self.print_with_quotes(v, buf, new_record);
        } else if self.escape_character.is_some() {
            self.print_with_escapes(v, buf);
        } else {
            buf.push_str(v);
        }
    }

    fn print_null_value(&self, buf: &mut String) {
        let char_seq: &str = match &self.null_string {
            None => constants::EMPTY,
            Some(ns) => {
                if self.quote_mode == Some(QuoteMode::All) {
                    if let Some(qns) = &self.quoted_null_string {
                        buf.push_str(qns);
                        return;
                    }
                }
                ns.as_str()
            }
        };
        buf.push_str(char_seq);
    }

    fn delimiter_chars(&self) -> Vec<char> {
        self.delimiter.chars().collect()
    }

    fn is_delimiter_start(&self, c: char, seq: &str, pos: usize, delim: &[char]) -> bool {
        if delim.is_empty() || c != delim[0] {
            return false;
        }
        let chars: Vec<char> = seq.chars().collect();
        if pos + delim.len() > chars.len() {
            return false;
        }
        for (i, &dc) in delim.iter().enumerate().skip(1) {
            if chars[pos + i] != dc {
                return false;
            }
        }
        true
    }

    fn ends_with_delimiter_prefix(&self, seq: &str, delim: &[char]) -> bool {
        let dl = delim.len();
        if dl < 2 {
            return false;
        }
        let chars: Vec<char> = seq.chars().collect();
        let len = chars.len();
        let start = if len >= dl { len - dl + 1 } else { 0 };
        for s in start..len {
            let mut matched = true;
            for j in 0..dl {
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

    /// Print value with quoting.
    pub fn print_with_quotes(&self, value: &str, buf: &mut String, new_record: bool) {
        let delim = self.delimiter_chars();
        let _delim_len = delim.len();
        let quote_char = self.quote_character.unwrap();
        let escape_char = if self.is_escape_character_set() { self.escape_character.unwrap() } else { quote_char };
        let quote_mode = self.quote_mode.unwrap_or(QuoteMode::Minimal);

        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();

        let should_quote = match quote_mode {
            QuoteMode::All | QuoteMode::AllNonNull => true,
            QuoteMode::NonNumeric => true, // treating all string values as non-numeric
            QuoteMode::None_ => {
                self.print_with_escapes(value, buf);
                return;
            }
            QuoteMode::Minimal => {
                if len == 0 {
                    new_record
                } else {
                    let c0 = chars[0];
                    if (c0 as u32) <= (constants::COMMENT as u32)
                        || c0.is_whitespace()
                        || (self.is_comment_marker_set() && c0 == self.comment_marker.unwrap())
                    {
                        true
                    } else {
                        let mut found = false;
                        let mut pos = 0;
                        while pos < len {
                            let c = chars[pos];
                            if c == '\n' || c == '\r' || c == quote_char || c == escape_char
                                || self.is_delimiter_start(c, value, pos, &delim)
                            {
                                found = true;
                                break;
                            }
                            pos += 1;
                        }
                        if !found {
                            let last = chars[len - 1];
                            if is_trim_char(last) || last.is_whitespace() {
                                found = true;
                            } else if self.ends_with_delimiter_prefix(value, &delim) {
                                found = true;
                            }
                        }
                        found
                    }
                }
            }
        };

        if !should_quote {
            buf.push_str(value);
            return;
        }

        buf.push(quote_char);
        let mut start = 0;
        let mut pos = 0;
        while pos < len {
            let c = chars[pos];
            if c == quote_char || c == escape_char {
                // write up to this point
                for &ch in &chars[start..pos] {
                    buf.push(ch);
                }
                buf.push(escape_char);
                start = pos;
            }
            pos += 1;
        }
        // write remaining
        for &ch in &chars[start..pos] {
            buf.push(ch);
        }
        buf.push(quote_char);
    }

    /// Print value with escaping (no quoting).
    pub fn print_with_escapes(&self, value: &str, buf: &mut String) {
        let delim = self.delimiter_chars();
        let delim_len = delim.len();
        let escape = self.escape_character.unwrap();
        let quote_char_opt = self.quote_character;
        let comment_opt = self.comment_marker;

        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();
        let mut start = 0;
        let mut pos = 0;

        while pos < len {
            let c = chars[pos];
            let is_delim = self.is_delimiter_start(c, value, pos, &delim);
            let is_cr = c == '\r';
            let is_lf = c == '\n';
            let is_comment = comment_opt.map_or(false, |cc| pos == 0 && c == cc);
            let needs_escape = is_cr
                || is_lf
                || c == escape
                || (quote_char_opt.map_or(false, |q| c == q))
                || is_delim
                || is_comment;

            if needs_escape {
                // flush up to here
                for &ch in &chars[start..pos] {
                    buf.push(ch);
                }
                let esc_target = if is_lf { 'n' } else if is_cr { 'r' } else { c };
                buf.push(escape);
                buf.push(esc_target);
                if is_delim {
                    for _i in 1..delim_len {
                        pos += 1;
                        let dc = chars[pos];
                        buf.push(escape);
                        buf.push(dc);
                    }
                }
                start = pos + 1;
            }
            pos += 1;
        }
        // flush remaining
        for &ch in &chars[start..] {
            buf.push(ch);
        }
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
        if let Some(sep) = &self.record_separator {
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
        Ok(())
    }
}
