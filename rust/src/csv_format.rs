use std::collections::HashSet;
use std::fmt;

use crate::constants;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::quote_mode::QuoteMode;

/// Immutable specification of a CSV format for parsing and writing.
///
/// Ports `CSVFormat` from Apache Commons CSV (Java) to Rust.
/// Use [`CsvFormat::builder()`] or the predefined constants to obtain instances.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvFormat {
    pub(crate) allow_missing_column_names: bool,
    pub(crate) auto_flush: bool,
    pub(crate) comment_marker: Option<char>,
    pub(crate) delimiter: String,
    pub(crate) duplicate_header_mode: DuplicateHeaderMode,
    pub(crate) escape_character: Option<char>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) headers: Option<Vec<String>>,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) lenient_eof: bool,
    pub(crate) max_rows: i64,
    pub(crate) null_string: Option<String>,
    pub(crate) quote_character: Option<char>,
    pub(crate) quoted_null_string: Option<String>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) record_separator: Option<String>,
    pub(crate) skip_header_record: bool,
    pub(crate) trailing_data: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trim: bool,
}

impl CsvFormat {
    fn from_builder(b: &Builder) -> Result<Self, String> {
        let fmt = CsvFormat {
            allow_missing_column_names: b.allow_missing_column_names,
            auto_flush: b.auto_flush,
            comment_marker: b.comment_marker,
            delimiter: b.delimiter.clone(),
            duplicate_header_mode: b.duplicate_header_mode,
            escape_character: b.escape_character,
            header_comments: b.header_comments.clone(),
            headers: b.headers.clone(),
            ignore_empty_lines: b.ignore_empty_lines,
            ignore_header_case: b.ignore_header_case,
            ignore_surrounding_spaces: b.ignore_surrounding_spaces,
            lenient_eof: b.lenient_eof,
            max_rows: b.max_rows,
            null_string: b.null_string.clone(),
            quote_character: b.quote_character,
            quoted_null_string: b.quoted_null_string.clone(),
            quote_mode: b.quote_mode,
            record_separator: b.record_separator.clone(),
            skip_header_record: b.skip_header_record,
            trailing_data: b.trailing_data,
            trailing_delimiter: b.trailing_delimiter,
            trim: b.trim,
        };
        fmt.validate()?;
        Ok(fmt)
    }

    fn validate(&self) -> Result<(), String> {
        if let Some(qc) = self.quote_character {
            if self.delimiter.contains(qc) {
                return Err(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    qc
                ));
            }
        }
        if let Some(ec) = self.escape_character {
            if self.delimiter.contains(ec) {
                return Err(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    ec
                ));
            }
        }
        if let Some(cm) = self.comment_marker {
            if self.delimiter.contains(cm) {
                return Err(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    cm
                ));
            }
        }
        if let (Some(qc), Some(cm)) = (self.quote_character, self.comment_marker) {
            if qc == cm {
                return Err(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    cm
                ));
            }
        }
        if let (Some(ec), Some(cm)) = (self.escape_character, self.comment_marker) {
            if ec == cm {
                return Err(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    cm
                ));
            }
        }
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err("Quote mode set to NONE but no escape character is set".to_owned());
        }
        if let Some(headers) = &self.headers {
            if self.duplicate_header_mode != DuplicateHeaderMode::AllowAll {
                let empty_dups_allowed =
                    self.duplicate_header_mode == DuplicateHeaderMode::AllowEmpty;
                let mut seen: HashSet<String> = HashSet::with_capacity(headers.len());
                for header in headers {
                    let is_blank = header.trim().is_empty();
                    let key = if is_blank {
                        String::new()
                    } else {
                        header.clone()
                    };
                    if !seen.insert(key) && !(is_blank && empty_dups_allowed) {
                        return Err(format!(
                            "The header contains a duplicate name: \"{}\" in {:?}. \
                             If this is valid then use CsvFormat::Builder::set_duplicate_header_mode().",
                            header, headers
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// Creates a new builder from a blank state (only delimiter set).
    pub fn new_format(delimiter: char) -> Result<Self, String> {
        Builder::new()
            .set_delimiter_char(delimiter)?
            .build()
    }

    /// Returns a builder initialised from the default settings
    /// (comma delimiter, double-quote, CRLF, ignore-empty-lines=true, AllowAll duplicate headers).
    pub fn builder() -> Builder {
        Builder::create()
    }

    /// Returns a builder pre-populated with this format's settings.
    pub fn to_builder(&self) -> Builder {
        Builder::from_format(self)
    }

    // ---- Predefined format constants ----------------------------------------

    /// Standard CSV format (RFC 4180-like but allowing empty lines).
    pub fn default_format() -> CsvFormat {
        Builder::create().build().unwrap()
    }

    /// Microsoft Excel CSV format.
    pub fn excel() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .set_trailing_data(true)
            .set_lenient_eof(true)
            .build()
            .unwrap()
    }

    /// Informix UNLOAD format (pipe-delimited, backslash-escape, LF record sep).
    pub fn informix_unload() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_delimiter_char(constants::PIPE)
            .unwrap()
            .set_escape(Some(constants::BACKSLASH))
            .unwrap()
            .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
            .unwrap()
            .set_record_separator_char(constants::LF)
            .build()
            .unwrap()
    }

    /// Informix UNLOAD CSV format (comma-delimited, double-quote, LF record sep).
    pub fn informix_unload_csv() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_delimiter_char(constants::COMMA.chars().next().unwrap())
            .unwrap()
            .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
            .unwrap()
            .set_record_separator_char(constants::LF)
            .build()
            .unwrap()
    }

    /// MongoDB CSV format (comma, double-quote as escape and quote, MINIMAL quoting).
    pub fn mongodb_csv() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_delimiter_char(constants::COMMA.chars().next().unwrap())
            .unwrap()
            .set_escape(Some(constants::DOUBLE_QUOTE_CHAR))
            .unwrap()
            .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
            .unwrap()
            .set_quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap()
    }

    /// MongoDB TSV format (tab, double-quote as escape and quote, MINIMAL quoting, no skip header).
    pub fn mongodb_tsv() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_delimiter_char(constants::TAB)
            .unwrap()
            .set_escape(Some(constants::DOUBLE_QUOTE_CHAR))
            .unwrap()
            .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
            .unwrap()
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_skip_header_record(false)
            .build()
            .unwrap()
    }

    /// MySQL SELECT INTO OUTFILE / LOAD DATA INFILE format.
    pub fn mysql() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_delimiter_char(constants::TAB)
            .unwrap()
            .set_escape(Some(constants::BACKSLASH))
            .unwrap()
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .unwrap()
            .set_record_separator_char(constants::LF)
            .set_null_string(Some(constants::SQL_NULL_STRING.to_owned()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap()
    }

    /// Oracle SQL*Loader format.
    /// Uses the platform line separator (System.lineSeparator() in Java).
    pub fn oracle() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_delimiter_char(',')
            .unwrap()
            .set_escape(Some(constants::BACKSLASH))
            .unwrap()
            .set_ignore_empty_lines(false)
            .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
            .unwrap()
            .set_null_string(Some(constants::SQL_NULL_STRING.to_owned()))
            .set_trim(true)
            .set_record_separator(Some(std::env::var("ORACLE_RECORD_SEP").unwrap_or_else(|_| "\n".to_owned())))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap()
    }

    /// PostgreSQL COPY CSV format.
    pub fn postgresql_csv() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_delimiter_char(',')
            .unwrap()
            .set_escape(None)
            .unwrap()
            .set_ignore_empty_lines(false)
            .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
            .unwrap()
            .set_record_separator_char(constants::LF)
            .set_null_string(Some(constants::EMPTY.to_owned()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap()
    }

    /// PostgreSQL COPY text format.
    pub fn postgresql_text() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_delimiter_char(constants::TAB)
            .unwrap()
            .set_escape(Some(constants::BACKSLASH))
            .unwrap()
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .unwrap()
            .set_record_separator_char(constants::LF)
            .set_null_string(Some(constants::SQL_NULL_STRING.to_owned()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap()
    }

    /// RFC 4180 strict format (no empty line skipping).
    pub fn rfc4180() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_ignore_empty_lines(false)
            .build()
            .unwrap()
    }

    /// Tab-delimited format (TDF/TSV).
    pub fn tdf() -> CsvFormat {
        Builder::from_format(&CsvFormat::default_format())
            .set_delimiter_char(constants::TAB)
            .unwrap()
            .set_ignore_surrounding_spaces(true)
            .build()
            .unwrap()
    }

    // ---- Predefined enum helper -----------------------------------------------

    /// Looks up a predefined format by name (matching Java's `CSVFormat.valueOf`).
    pub fn value_of(name: &str) -> Option<CsvFormat> {
        match name {
            "Default" => Some(CsvFormat::default_format()),
            "Excel" => Some(CsvFormat::excel()),
            "InformixUnload" => Some(CsvFormat::informix_unload()),
            "InformixUnloadCsv" => Some(CsvFormat::informix_unload_csv()),
            "MongoDBCsv" => Some(CsvFormat::mongodb_csv()),
            "MongoDBTsv" => Some(CsvFormat::mongodb_tsv()),
            "MySQL" => Some(CsvFormat::mysql()),
            "Oracle" => Some(CsvFormat::oracle()),
            "PostgreSQLCsv" => Some(CsvFormat::postgresql_csv()),
            "PostgreSQLText" => Some(CsvFormat::postgresql_text()),
            "RFC4180" => Some(CsvFormat::rfc4180()),
            "TDF" => Some(CsvFormat::tdf()),
            _ => None,
        }
    }

    // ---- Getters --------------------------------------------------------------

    pub fn get_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn get_auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn get_comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn get_delimiter(&self) -> char {
        self.delimiter.chars().next().unwrap()
    }

    pub fn get_delimiter_string(&self) -> &str {
        &self.delimiter
    }

    pub fn get_duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    pub fn get_escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn get_escape_char(&self) -> char {
        self.escape_character.unwrap_or('\0')
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    pub fn get_header(&self) -> Option<Vec<String>> {
        self.headers.clone()
    }

    pub fn get_header_comments(&self) -> Option<Vec<String>> {
        self.header_comments.clone()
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

    pub fn get_lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn get_max_rows(&self) -> i64 {
        self.max_rows
    }

    pub fn get_null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    pub fn get_quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn get_quoted_null_string(&self) -> Option<&str> {
        self.quoted_null_string.as_deref()
    }

    pub fn get_quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn get_record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn get_skip_header_record(&self) -> bool {
        self.skip_header_record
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

    /// Returns delimiter as a char array (for use by the lexer).
    pub fn get_delimiter_char_array(&self) -> Vec<char> {
        self.delimiter.chars().collect()
    }

    /// Trims a string the same way `String.trim()` does in Java (strips chars <= SP).
    pub fn trim_str(s: &str) -> &str {
        let bytes = s.as_bytes();
        let start = bytes.iter().position(|&b| b > b' ').unwrap_or(bytes.len());
        let end = bytes.iter().rposition(|&b| b > b' ').map(|i| i + 1).unwrap_or(0);
        if start >= end { "" } else { &s[start..end] }
    }
}

impl fmt::Display for CsvFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Delimiter=<{}> QuoteChar=<{:?}> QuoteMode=<{:?}> CommentStart=<{:?}> \
             RecordSeparator=<{:?}> EmptyLines=<{}> IgnoreSurroundingSpaces=<{}> \
             IgnoreHeaderCase=<{}> SkipHeaderRecord=<{}>",
            self.delimiter,
            self.quote_character,
            self.quote_mode,
            self.comment_marker,
            self.record_separator,
            self.ignore_empty_lines,
            self.ignore_surrounding_spaces,
            self.ignore_header_case,
            self.skip_header_record,
        )
    }
}

// ---- Builder -----------------------------------------------------------------

/// Fluent builder for [`CsvFormat`].
///
/// Ports `CSVFormat.Builder` from Apache Commons CSV (Java) to Rust.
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
    /// Creates a new default builder (comma, double-quote, CRLF, ignore-empty-lines, ALLOW_ALL).
    pub fn create() -> Self {
        Builder::new()
            .set_delimiter(constants::COMMA.to_owned())
            .unwrap()
            .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
            .unwrap()
            .set_record_separator(Some(constants::CRLF.to_owned()))
            .set_ignore_empty_lines(true)
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowAll)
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

    /// Creates a builder copying all settings from an existing format.
    pub fn from_format(fmt: &CsvFormat) -> Self {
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

    /// Builds the [`CsvFormat`], running validation.
    pub fn build(self) -> Result<CsvFormat, String> {
        CsvFormat::from_builder(&self)
    }

    // ---- setters -------------------------------------------------------------

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v;
        self
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.auto_flush = v;
        self
    }

    pub fn set_comment_marker(mut self, v: Option<char>) -> Result<Self, String> {
        if let Some(c) = v {
            if is_line_break(c) {
                return Err("The comment start marker character cannot be a line break".to_owned());
            }
        }
        self.comment_marker = v;
        Ok(self)
    }

    pub fn set_delimiter_char(self, c: char) -> Result<Self, String> {
        self.set_delimiter(c.to_string())
    }

    pub fn set_delimiter(mut self, s: String) -> Result<Self, String> {
        if contains_line_break(&s) {
            return Err("The delimiter cannot be a line break".to_owned());
        }
        if s.is_empty() {
            return Err("The delimiter cannot be empty".to_owned());
        }
        self.delimiter = s;
        Ok(self)
    }

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        self.duplicate_header_mode = mode;
        self
    }

    pub fn set_escape(mut self, v: Option<char>) -> Result<Self, String> {
        if let Some(c) = v {
            if is_line_break(c) {
                return Err("The escape character cannot be a line break".to_owned());
            }
        }
        self.escape_character = v;
        Ok(self)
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

    pub fn set_null_string(mut self, v: Option<String>) -> Self {
        self.null_string = v;
        self = self.refresh_quoted_null_string();
        self
    }

    pub fn set_quote(mut self, v: Option<char>) -> Result<Self, String> {
        if let Some(c) = v {
            if is_line_break(c) {
                return Err("The quoteCharacter cannot be a line break".to_owned());
            }
        }
        self.quote_character = v;
        self = self.refresh_quoted_null_string();
        Ok(self)
    }

    pub fn set_quote_mode(mut self, v: Option<QuoteMode>) -> Self {
        self.quote_mode = v;
        self
    }

    pub fn set_record_separator_char(self, c: char) -> Self {
        self.set_record_separator(Some(c.to_string()))
    }

    pub fn set_record_separator(mut self, v: Option<String>) -> Self {
        self.record_separator = v;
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

    // Mirrors Java's setQuotedNullString(): quote + nullString + quote
    fn refresh_quoted_null_string(mut self) -> Self {
        let q = self.quote_character.unwrap_or(constants::DOUBLE_QUOTE_CHAR);
        self.quoted_null_string = self.null_string.as_ref().map(|ns| {
            format!("{}{}{}", q, ns, q)
        });
        self
    }
}

// ---- helpers -----------------------------------------------------------------

fn is_line_break(c: char) -> bool {
    c == constants::LF || c == constants::CR
}

fn contains_line_break(s: &str) -> bool {
    s.contains(constants::LF) || s.contains(constants::CR)
}

// ---- Predefined enum ---------------------------------------------------------

/// Mirrors the `CSVFormat.Predefined` Java enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Predefined {
    Default,
    Excel,
    InformixUnload,
    InformixUnloadCsv,
    MongoDBCsv,
    MongoDBTsv,
    MySQL,
    Oracle,
    PostgreSQLCsv,
    PostgreSQLText,
    RFC4180,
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
            Predefined::MongoDBCsv => CsvFormat::mongodb_csv(),
            Predefined::MongoDBTsv => CsvFormat::mongodb_tsv(),
            Predefined::MySQL => CsvFormat::mysql(),
            Predefined::Oracle => CsvFormat::oracle(),
            Predefined::PostgreSQLCsv => CsvFormat::postgresql_csv(),
            Predefined::PostgreSQLText => CsvFormat::postgresql_text(),
            Predefined::RFC4180 => CsvFormat::rfc4180(),
            Predefined::Tdf => CsvFormat::tdf(),
        }
    }
}

// ---- tests -------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quote_mode::QuoteMode;
    use crate::duplicate_header_mode::DuplicateHeaderMode;

    // --- Default format ---

    #[test]
    fn default_delimiter_is_comma() {
        let fmt = CsvFormat::default_format();
        assert_eq!(fmt.get_delimiter_string(), ",");
    }

    #[test]
    fn default_quote_is_double_quote() {
        let fmt = CsvFormat::default_format();
        assert_eq!(fmt.get_quote_character(), Some('"'));
    }

    #[test]
    fn default_record_separator_is_crlf() {
        let fmt = CsvFormat::default_format();
        assert_eq!(fmt.get_record_separator(), Some("\r\n"));
    }

    #[test]
    fn default_ignore_empty_lines_is_true() {
        let fmt = CsvFormat::default_format();
        assert!(fmt.get_ignore_empty_lines());
    }

    #[test]
    fn default_duplicate_header_mode_is_allow_all() {
        let fmt = CsvFormat::default_format();
        assert_eq!(fmt.get_duplicate_header_mode(), DuplicateHeaderMode::AllowAll);
    }

    #[test]
    fn default_no_escape() {
        assert!(CsvFormat::default_format().get_escape_character().is_none());
    }

    #[test]
    fn default_no_comment_marker() {
        assert!(CsvFormat::default_format().get_comment_marker().is_none());
    }

    #[test]
    fn default_no_null_string() {
        assert!(CsvFormat::default_format().get_null_string().is_none());
    }

    #[test]
    fn default_skip_header_record_is_false() {
        assert!(!CsvFormat::default_format().get_skip_header_record());
    }

    // --- Excel format ---

    #[test]
    fn excel_delimiter_is_comma() {
        assert_eq!(CsvFormat::excel().get_delimiter_string(), ",");
    }

    #[test]
    fn excel_quote_is_double_quote() {
        assert_eq!(CsvFormat::excel().get_quote_character(), Some('"'));
    }

    #[test]
    fn excel_record_separator_is_crlf() {
        assert_eq!(CsvFormat::excel().get_record_separator(), Some("\r\n"));
    }

    #[test]
    fn excel_ignore_empty_lines_is_false() {
        assert!(!CsvFormat::excel().get_ignore_empty_lines());
    }

    #[test]
    fn excel_allow_missing_column_names_is_true() {
        assert!(CsvFormat::excel().get_allow_missing_column_names());
    }

    #[test]
    fn excel_trailing_data_is_true() {
        assert!(CsvFormat::excel().get_trailing_data());
    }

    #[test]
    fn excel_lenient_eof_is_true() {
        assert!(CsvFormat::excel().get_lenient_eof());
    }

    // --- RFC4180 format ---

    #[test]
    fn rfc4180_delimiter_is_comma() {
        assert_eq!(CsvFormat::rfc4180().get_delimiter_string(), ",");
    }

    #[test]
    fn rfc4180_quote_is_double_quote() {
        assert_eq!(CsvFormat::rfc4180().get_quote_character(), Some('"'));
    }

    #[test]
    fn rfc4180_record_separator_is_crlf() {
        assert_eq!(CsvFormat::rfc4180().get_record_separator(), Some("\r\n"));
    }

    #[test]
    fn rfc4180_ignore_empty_lines_is_false() {
        assert!(!CsvFormat::rfc4180().get_ignore_empty_lines());
    }

    // --- TDF format ---

    #[test]
    fn tdf_delimiter_is_tab() {
        assert_eq!(CsvFormat::tdf().get_delimiter_string(), "\t");
    }

    #[test]
    fn tdf_ignore_surrounding_spaces_is_true() {
        assert!(CsvFormat::tdf().get_ignore_surrounding_spaces());
    }

    #[test]
    fn tdf_record_separator_is_crlf() {
        assert_eq!(CsvFormat::tdf().get_record_separator(), Some("\r\n"));
    }

    // --- MySQL format ---

    #[test]
    fn mysql_delimiter_is_tab() {
        assert_eq!(CsvFormat::mysql().get_delimiter_string(), "\t");
    }

    #[test]
    fn mysql_escape_is_backslash() {
        assert_eq!(CsvFormat::mysql().get_escape_character(), Some('\\'));
    }

    #[test]
    fn mysql_ignore_empty_lines_is_false() {
        assert!(!CsvFormat::mysql().get_ignore_empty_lines());
    }

    #[test]
    fn mysql_no_quote_character() {
        assert!(CsvFormat::mysql().get_quote_character().is_none());
    }

    #[test]
    fn mysql_record_separator_is_lf() {
        assert_eq!(CsvFormat::mysql().get_record_separator(), Some("\n"));
    }

    #[test]
    fn mysql_null_string_is_backslash_n() {
        assert_eq!(CsvFormat::mysql().get_null_string(), Some("\\N"));
    }

    #[test]
    fn mysql_quote_mode_is_all_non_null() {
        assert_eq!(CsvFormat::mysql().get_quote_mode(), Some(QuoteMode::AllNonNull));
    }

    // --- PostgreSQL CSV format ---

    #[test]
    fn postgresql_csv_delimiter_is_comma() {
        assert_eq!(CsvFormat::postgresql_csv().get_delimiter_string(), ",");
    }

    #[test]
    fn postgresql_csv_no_escape() {
        assert!(CsvFormat::postgresql_csv().get_escape_character().is_none());
    }

    #[test]
    fn postgresql_csv_ignore_empty_lines_is_false() {
        assert!(!CsvFormat::postgresql_csv().get_ignore_empty_lines());
    }

    #[test]
    fn postgresql_csv_quote_is_double_quote() {
        assert_eq!(CsvFormat::postgresql_csv().get_quote_character(), Some('"'));
    }

    #[test]
    fn postgresql_csv_record_separator_is_lf() {
        assert_eq!(CsvFormat::postgresql_csv().get_record_separator(), Some("\n"));
    }

    #[test]
    fn postgresql_csv_null_string_is_empty() {
        assert_eq!(CsvFormat::postgresql_csv().get_null_string(), Some(""));
    }

    #[test]
    fn postgresql_csv_quote_mode_is_all_non_null() {
        assert_eq!(CsvFormat::postgresql_csv().get_quote_mode(), Some(QuoteMode::AllNonNull));
    }

    // --- PostgreSQL Text format ---

    #[test]
    fn postgresql_text_delimiter_is_tab() {
        assert_eq!(CsvFormat::postgresql_text().get_delimiter_string(), "\t");
    }

    #[test]
    fn postgresql_text_escape_is_backslash() {
        assert_eq!(CsvFormat::postgresql_text().get_escape_character(), Some('\\'));
    }

    #[test]
    fn postgresql_text_no_quote_character() {
        assert!(CsvFormat::postgresql_text().get_quote_character().is_none());
    }

    #[test]
    fn postgresql_text_record_separator_is_lf() {
        assert_eq!(CsvFormat::postgresql_text().get_record_separator(), Some("\n"));
    }

    #[test]
    fn postgresql_text_null_string_is_backslash_n() {
        assert_eq!(CsvFormat::postgresql_text().get_null_string(), Some("\\N"));
    }

    #[test]
    fn postgresql_text_quote_mode_is_all_non_null() {
        assert_eq!(CsvFormat::postgresql_text().get_quote_mode(), Some(QuoteMode::AllNonNull));
    }

    // --- InformixUnload format ---

    #[test]
    fn informix_unload_delimiter_is_pipe() {
        assert_eq!(CsvFormat::informix_unload().get_delimiter_string(), "|");
    }

    #[test]
    fn informix_unload_escape_is_backslash() {
        assert_eq!(CsvFormat::informix_unload().get_escape_character(), Some('\\'));
    }

    #[test]
    fn informix_unload_quote_is_double_quote() {
        assert_eq!(CsvFormat::informix_unload().get_quote_character(), Some('"'));
    }

    #[test]
    fn informix_unload_record_separator_is_lf() {
        assert_eq!(CsvFormat::informix_unload().get_record_separator(), Some("\n"));
    }

    // --- InformixUnloadCsv format ---

    #[test]
    fn informix_unload_csv_delimiter_is_comma() {
        assert_eq!(CsvFormat::informix_unload_csv().get_delimiter_string(), ",");
    }

    #[test]
    fn informix_unload_csv_quote_is_double_quote() {
        assert_eq!(CsvFormat::informix_unload_csv().get_quote_character(), Some('"'));
    }

    #[test]
    fn informix_unload_csv_record_separator_is_lf() {
        assert_eq!(CsvFormat::informix_unload_csv().get_record_separator(), Some("\n"));
    }

    // --- MongoDB CSV format ---

    #[test]
    fn mongodb_csv_delimiter_is_comma() {
        assert_eq!(CsvFormat::mongodb_csv().get_delimiter_string(), ",");
    }

    #[test]
    fn mongodb_csv_escape_is_double_quote() {
        assert_eq!(CsvFormat::mongodb_csv().get_escape_character(), Some('"'));
    }

    #[test]
    fn mongodb_csv_quote_is_double_quote() {
        assert_eq!(CsvFormat::mongodb_csv().get_quote_character(), Some('"'));
    }

    #[test]
    fn mongodb_csv_quote_mode_is_minimal() {
        assert_eq!(CsvFormat::mongodb_csv().get_quote_mode(), Some(QuoteMode::Minimal));
    }

    // --- MongoDB TSV format ---

    #[test]
    fn mongodb_tsv_delimiter_is_tab() {
        assert_eq!(CsvFormat::mongodb_tsv().get_delimiter_string(), "\t");
    }

    #[test]
    fn mongodb_tsv_escape_is_double_quote() {
        assert_eq!(CsvFormat::mongodb_tsv().get_escape_character(), Some('"'));
    }

    #[test]
    fn mongodb_tsv_quote_is_double_quote() {
        assert_eq!(CsvFormat::mongodb_tsv().get_quote_character(), Some('"'));
    }

    #[test]
    fn mongodb_tsv_quote_mode_is_minimal() {
        assert_eq!(CsvFormat::mongodb_tsv().get_quote_mode(), Some(QuoteMode::Minimal));
    }

    #[test]
    fn mongodb_tsv_skip_header_record_is_false() {
        assert!(!CsvFormat::mongodb_tsv().get_skip_header_record());
    }

    // --- Oracle format ---

    #[test]
    fn oracle_delimiter_is_comma() {
        assert_eq!(CsvFormat::oracle().get_delimiter_string(), ",");
    }

    #[test]
    fn oracle_escape_is_backslash() {
        assert_eq!(CsvFormat::oracle().get_escape_character(), Some('\\'));
    }

    #[test]
    fn oracle_ignore_empty_lines_is_false() {
        assert!(!CsvFormat::oracle().get_ignore_empty_lines());
    }

    #[test]
    fn oracle_quote_is_double_quote() {
        assert_eq!(CsvFormat::oracle().get_quote_character(), Some('"'));
    }

    #[test]
    fn oracle_null_string_is_backslash_n() {
        assert_eq!(CsvFormat::oracle().get_null_string(), Some("\\N"));
    }

    #[test]
    fn oracle_trim_is_true() {
        assert!(CsvFormat::oracle().get_trim());
    }

    #[test]
    fn oracle_quote_mode_is_minimal() {
        assert_eq!(CsvFormat::oracle().get_quote_mode(), Some(QuoteMode::Minimal));
    }

    // --- Predefined enum ---

    #[test]
    fn predefined_default_matches_default_format() {
        assert_eq!(Predefined::Default.get_format(), CsvFormat::default_format());
    }

    #[test]
    fn predefined_excel_matches_excel_format() {
        assert_eq!(Predefined::Excel.get_format(), CsvFormat::excel());
    }

    #[test]
    fn predefined_mysql_matches_mysql_format() {
        assert_eq!(Predefined::MySQL.get_format(), CsvFormat::mysql());
    }

    #[test]
    fn predefined_rfc4180_matches_rfc4180_format() {
        assert_eq!(Predefined::RFC4180.get_format(), CsvFormat::rfc4180());
    }

    #[test]
    fn predefined_tdf_matches_tdf_format() {
        assert_eq!(Predefined::Tdf.get_format(), CsvFormat::tdf());
    }

    // --- value_of ---

    #[test]
    fn value_of_default_returns_some() {
        assert!(CsvFormat::value_of("Default").is_some());
    }

    #[test]
    fn value_of_unknown_returns_none() {
        assert!(CsvFormat::value_of("NotARealFormat").is_none());
    }

    // --- Builder ---

    #[test]
    fn builder_round_trip_preserves_settings() {
        let original = CsvFormat::mysql();
        let rebuilt = original.to_builder().build().unwrap();
        assert_eq!(original, rebuilt);
    }

    #[test]
    fn builder_set_delimiter_rejects_line_break() {
        let result = Builder::create().set_delimiter("\n".to_owned());
        assert!(result.is_err());
    }

    #[test]
    fn builder_set_delimiter_rejects_empty() {
        let result = Builder::create().set_delimiter(String::new());
        assert!(result.is_err());
    }

    #[test]
    fn builder_set_comment_marker_rejects_line_break() {
        let result = Builder::create().set_comment_marker(Some('\n'));
        assert!(result.is_err());
    }

    #[test]
    fn builder_set_escape_rejects_line_break() {
        let result = Builder::create().set_escape(Some('\r'));
        assert!(result.is_err());
    }

    #[test]
    fn builder_set_quote_rejects_line_break() {
        let result = Builder::create().set_quote(Some('\n'));
        assert!(result.is_err());
    }

    // --- validate() ---

    #[test]
    fn validate_rejects_quote_same_as_delimiter() {
        let result = Builder::create()
            .set_delimiter(",".to_owned())
            .unwrap()
            .set_quote(Some(','))
            .unwrap()
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn validate_rejects_escape_same_as_delimiter() {
        let result = Builder::create()
            .set_delimiter(",".to_owned())
            .unwrap()
            .set_escape(Some(','))
            .unwrap()
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn validate_rejects_comment_same_as_delimiter() {
        let result = Builder::create()
            .set_delimiter(",".to_owned())
            .unwrap()
            .set_comment_marker(Some(','))
            .unwrap()
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn validate_rejects_quote_same_as_comment() {
        let result = Builder::create()
            .set_comment_marker(Some('"'))
            .unwrap()
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn validate_rejects_escape_same_as_comment() {
        let result = Builder::create()
            .set_comment_marker(Some('#'))
            .unwrap()
            .set_escape(Some('#'))
            .unwrap()
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn validate_rejects_none_quote_mode_without_escape() {
        let result = Builder::create()
            .set_quote_mode(Some(QuoteMode::None))
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn validate_allows_none_quote_mode_with_escape() {
        let result = Builder::create()
            .set_escape(Some('\\'))
            .unwrap()
            .set_quote_mode(Some(QuoteMode::None))
            .build();
        assert!(result.is_ok());
    }

    // --- quoted_null_string ---

    #[test]
    fn quoted_null_string_set_when_null_string_set() {
        let fmt = Builder::create()
            .set_null_string(Some("NULL".to_owned()))
            .build()
            .unwrap();
        assert_eq!(fmt.get_quoted_null_string(), Some("\"NULL\""));
    }

    #[test]
    fn quoted_null_string_uses_custom_quote() {
        let fmt = Builder::create()
            .set_quote(Some('\''))
            .unwrap()
            .set_null_string(Some("NULL".to_owned()))
            .build()
            .unwrap();
        assert_eq!(fmt.get_quoted_null_string(), Some("'NULL'"));
    }

    #[test]
    fn quoted_null_string_none_when_no_null_string() {
        let fmt = CsvFormat::default_format();
        assert!(fmt.get_quoted_null_string().is_none());
    }

    // --- trim helper ---

    #[test]
    fn trim_str_removes_leading_trailing_spaces() {
        assert_eq!(CsvFormat::trim_str("  hello  "), "hello");
    }

    #[test]
    fn trim_str_removes_control_chars() {
        assert_eq!(CsvFormat::trim_str("\t\nhello\r\n"), "hello");
    }

    #[test]
    fn trim_str_empty_stays_empty() {
        assert_eq!(CsvFormat::trim_str(""), "");
    }

    // --- is_comment_marker_set / is_escape_character_set ---

    #[test]
    fn is_comment_marker_set_false_by_default() {
        assert!(!CsvFormat::default_format().is_comment_marker_set());
    }

    #[test]
    fn is_escape_character_set_false_by_default() {
        assert!(!CsvFormat::default_format().is_escape_character_set());
    }

    #[test]
    fn is_escape_character_set_true_for_mysql() {
        assert!(CsvFormat::mysql().is_escape_character_set());
    }

    // --- duplicate header validation ---

    #[test]
    fn validate_rejects_duplicate_header_in_disallow_mode() {
        let result = Builder::create()
            .set_header(Some(vec!["a".to_owned(), "b".to_owned(), "a".to_owned()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::Disallow)
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn validate_allows_duplicate_header_in_allow_all_mode() {
        let result = Builder::create()
            .set_header(Some(vec!["a".to_owned(), "a".to_owned()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowAll)
            .build();
        assert!(result.is_ok());
    }

    // --- Display ---

    #[test]
    fn display_is_non_empty() {
        let s = format!("{}", CsvFormat::default_format());
        assert!(!s.is_empty());
    }

    // --- new_format ---

    #[test]
    fn new_format_sets_delimiter() {
        let fmt = CsvFormat::new_format(';').unwrap();
        assert_eq!(fmt.get_delimiter_string(), ";");
    }

    #[test]
    fn new_format_rejects_line_break_delimiter() {
        assert!(CsvFormat::new_format('\n').is_err());
    }
}
