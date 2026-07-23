use crate::constants;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::quote_mode::QuoteMode;
use std::collections::HashSet;
use std::sync::OnceLock;

/// Immutable configuration for CSV parsing and writing.
#[derive(Debug, Clone, PartialEq)]
pub struct CsvFormat {
    pub(crate) delimiter: String,
    pub(crate) quote_character: Option<char>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) escape_character: Option<char>,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) record_separator: Option<String>,
    pub(crate) null_string: Option<String>,
    pub(crate) quoted_null_string: Option<String>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) headers: Option<Vec<String>>,
    pub(crate) skip_header_record: bool,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) trim: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trailing_data: bool,
    pub(crate) auto_flush: bool,
    pub(crate) duplicate_header_mode: Option<DuplicateHeaderMode>,
    pub(crate) lenient_eof: bool,
    pub(crate) max_rows: i64,
}

/// Builder for [`CsvFormat`].
#[derive(Debug, Clone)]
pub struct Builder {
    delimiter: String,
    quote_character: Option<char>,
    quote_mode: Option<QuoteMode>,
    comment_marker: Option<char>,
    escape_character: Option<char>,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    record_separator: Option<String>,
    null_string: Option<String>,
    quoted_null_string: Option<String>,
    header_comments: Option<Vec<String>>,
    headers: Option<Vec<String>>,
    skip_header_record: bool,
    allow_missing_column_names: bool,
    ignore_header_case: bool,
    trim: bool,
    trailing_delimiter: bool,
    trailing_data: bool,
    auto_flush: bool,
    duplicate_header_mode: Option<DuplicateHeaderMode>,
    lenient_eof: bool,
    max_rows: i64,
}

impl Builder {
    /// Creates a default builder (comma-delimited, double-quote, CRLF, ignore empty lines).
    pub fn new() -> Self {
        Builder {
            delimiter: constants::COMMA.to_string(),
            quote_character: Some(constants::DOUBLE_QUOTE_CHAR),
            quote_mode: None,
            comment_marker: None,
            escape_character: None,
            ignore_surrounding_spaces: false,
            ignore_empty_lines: true,
            record_separator: Some(constants::CRLF.to_string()),
            null_string: None,
            quoted_null_string: None,
            header_comments: None,
            headers: None,
            skip_header_record: false,
            allow_missing_column_names: false,
            ignore_header_case: false,
            trim: false,
            trailing_delimiter: false,
            trailing_data: false,
            auto_flush: false,
            duplicate_header_mode: Some(DuplicateHeaderMode::AllowAll),
            lenient_eof: false,
            max_rows: 0,
        }
    }

    /// Creates a builder pre-populated from an existing format.
    pub fn from_format(fmt: &CsvFormat) -> Self {
        Builder {
            delimiter: fmt.delimiter.clone(),
            quote_character: fmt.quote_character,
            quote_mode: fmt.quote_mode,
            comment_marker: fmt.comment_marker,
            escape_character: fmt.escape_character,
            ignore_surrounding_spaces: fmt.ignore_surrounding_spaces,
            ignore_empty_lines: fmt.ignore_empty_lines,
            record_separator: fmt.record_separator.clone(),
            null_string: fmt.null_string.clone(),
            quoted_null_string: fmt.quoted_null_string.clone(),
            header_comments: fmt.header_comments.clone(),
            headers: fmt.headers.clone(),
            skip_header_record: fmt.skip_header_record,
            allow_missing_column_names: fmt.allow_missing_column_names,
            ignore_header_case: fmt.ignore_header_case,
            trim: fmt.trim,
            trailing_delimiter: fmt.trailing_delimiter,
            trailing_data: fmt.trailing_data,
            auto_flush: fmt.auto_flush,
            duplicate_header_mode: fmt.duplicate_header_mode,
            lenient_eof: fmt.lenient_eof,
            max_rows: fmt.max_rows,
        }
    }

    /// Builds the [`CsvFormat`], returning an error if validation fails.
    pub fn build(self) -> Result<CsvFormat, String> {
        let fmt = CsvFormat {
            delimiter: self.delimiter,
            quote_character: self.quote_character,
            quote_mode: self.quote_mode,
            comment_marker: self.comment_marker,
            escape_character: self.escape_character,
            ignore_surrounding_spaces: self.ignore_surrounding_spaces,
            ignore_empty_lines: self.ignore_empty_lines,
            record_separator: self.record_separator,
            null_string: self.null_string,
            quoted_null_string: self.quoted_null_string,
            header_comments: self.header_comments,
            headers: self.headers,
            skip_header_record: self.skip_header_record,
            allow_missing_column_names: self.allow_missing_column_names,
            ignore_header_case: self.ignore_header_case,
            trim: self.trim,
            trailing_delimiter: self.trailing_delimiter,
            trailing_data: self.trailing_data,
            auto_flush: self.auto_flush,
            duplicate_header_mode: self.duplicate_header_mode,
            lenient_eof: self.lenient_eof,
            max_rows: self.max_rows,
        };
        fmt.validate()?;
        Ok(fmt)
    }

    fn recompute_quoted_null_string(&mut self) {
        let q = self.quote_character.unwrap_or(constants::DOUBLE_QUOTE_CHAR);
        self.quoted_null_string = self
            .null_string
            .as_ref()
            .map(|ns| format!("{}{}{}", q, ns, q));
    }

    pub fn set_delimiter_char(mut self, delimiter: char) -> Self {
        let s = delimiter.to_string();
        if s.contains(constants::CR) || s.contains(constants::LF) {
            panic!("The delimiter cannot be a line break");
        }
        self.delimiter = s;
        self
    }

    pub fn set_delimiter(mut self, delimiter: &str) -> Self {
        if delimiter.is_empty() {
            panic!("The delimiter cannot be empty");
        }
        if delimiter.contains(constants::CR) || delimiter.contains(constants::LF) {
            panic!("The delimiter cannot be a line break");
        }
        self.delimiter = delimiter.to_string();
        self
    }

    pub fn set_quote_char(mut self, quote: char) -> Self {
        if quote == constants::CR || quote == constants::LF {
            panic!("The quoteCharacter cannot be a line break");
        }
        self.quote_character = Some(quote);
        self.recompute_quoted_null_string();
        self
    }

    pub fn set_quote(mut self, quote: Option<char>) -> Self {
        if let Some(q) = quote {
            if q == constants::CR || q == constants::LF {
                panic!("The quoteCharacter cannot be a line break");
            }
        }
        self.quote_character = quote;
        self.recompute_quoted_null_string();
        self
    }

    pub fn set_quote_mode(mut self, mode: Option<QuoteMode>) -> Self {
        self.quote_mode = mode;
        self
    }

    pub fn set_comment_marker_char(mut self, marker: char) -> Self {
        if marker == constants::CR || marker == constants::LF {
            panic!("The comment start marker character cannot be a line break");
        }
        self.comment_marker = Some(marker);
        self
    }

    pub fn set_comment_marker(mut self, marker: Option<char>) -> Self {
        if let Some(m) = marker {
            if m == constants::CR || m == constants::LF {
                panic!("The comment start marker character cannot be a line break");
            }
        }
        self.comment_marker = marker;
        self
    }

    pub fn set_escape_char(mut self, escape: char) -> Self {
        if escape == constants::CR || escape == constants::LF {
            panic!("The escape character cannot be a line break");
        }
        self.escape_character = Some(escape);
        self
    }

    pub fn set_escape(mut self, escape: Option<char>) -> Self {
        if let Some(e) = escape {
            if e == constants::CR || e == constants::LF {
                panic!("The escape character cannot be a line break");
            }
        }
        self.escape_character = escape;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.ignore_surrounding_spaces = v;
        self
    }

    pub fn set_ignore_empty_lines(mut self, v: bool) -> Self {
        self.ignore_empty_lines = v;
        self
    }

    pub fn set_record_separator_char(mut self, sep: char) -> Self {
        self.record_separator = Some(sep.to_string());
        self
    }

    pub fn set_record_separator(mut self, sep: Option<&str>) -> Self {
        self.record_separator = sep.map(|s| s.to_string());
        self
    }

    pub fn set_null_string(mut self, s: Option<&str>) -> Self {
        self.null_string = s.map(|v| v.to_string());
        self.recompute_quoted_null_string();
        self
    }

    pub fn set_header_comments(mut self, comments: Option<Vec<String>>) -> Self {
        self.header_comments = comments;
        self
    }

    pub fn set_headers(mut self, headers: Option<Vec<String>>) -> Self {
        self.headers = headers;
        self
    }

    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.skip_header_record = v;
        self
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v;
        self
    }

    pub fn set_ignore_header_case(mut self, v: bool) -> Self {
        self.ignore_header_case = v;
        self
    }

    pub fn set_trim(mut self, v: bool) -> Self {
        self.trim = v;
        self
    }

    pub fn set_trailing_delimiter(mut self, v: bool) -> Self {
        self.trailing_delimiter = v;
        self
    }

    pub fn set_trailing_data(mut self, v: bool) -> Self {
        self.trailing_data = v;
        self
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.auto_flush = v;
        self
    }

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        self.duplicate_header_mode = Some(mode);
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
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

impl CsvFormat {
    /// Returns a new builder pre-populated from this format.
    pub fn builder(&self) -> Builder {
        Builder::from_format(self)
    }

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
        if let (Some(headers), Some(dup_mode)) = (&self.headers, self.duplicate_header_mode) {
            if dup_mode != DuplicateHeaderMode::AllowAll {
                let mut seen: HashSet<String> = HashSet::new();
                let empty_dups_allowed = dup_mode == DuplicateHeaderMode::AllowEmpty;
                for h in headers {
                    let blank = h.trim().is_empty();
                    let key = if blank { String::new() } else { h.clone() };
                    if !seen.insert(key) && !(blank && empty_dups_allowed) {
                        return Err(format!(
                            "The header contains a duplicate name: \"{}\" in {:?}.",
                            h, headers
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    // --- Accessors ---

    pub fn get_delimiter(&self) -> &str {
        &self.delimiter
    }

    pub fn get_delimiter_char(&self) -> char {
        self.delimiter.chars().next().unwrap()
    }

    pub fn get_quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn get_quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn get_comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn get_escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn get_ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn get_ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn get_record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn get_null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn get_quoted_null_string(&self) -> Option<&str> {
        self.quoted_null_string.as_deref()
    }

    pub fn get_header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    pub fn get_header(&self) -> Option<&[String]> {
        self.headers.as_deref()
    }

    pub fn get_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn get_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn get_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn get_trim(&self) -> bool {
        self.trim
    }

    pub fn get_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn get_trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn get_auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn get_duplicate_header_mode(&self) -> Option<DuplicateHeaderMode> {
        self.duplicate_header_mode
    }

    pub fn get_lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn get_max_rows(&self) -> i64 {
        self.max_rows
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    pub fn use_max_rows(&self) -> bool {
        self.max_rows > 0
    }
}

// --- Predefined formats ---

static DEFAULT_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static EXCEL_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static INFORMIX_UNLOAD_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static INFORMIX_UNLOAD_CSV_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static MONGODB_CSV_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static MONGODB_TSV_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static MYSQL_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static ORACLE_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static POSTGRESQL_CSV_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static POSTGRESQL_TEXT_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static RFC4180_FORMAT: OnceLock<CsvFormat> = OnceLock::new();
static TDF_FORMAT: OnceLock<CsvFormat> = OnceLock::new();

/// Standard comma-separated format, allowing empty lines.
pub fn default_format() -> &'static CsvFormat {
    DEFAULT_FORMAT.get_or_init(|| {
        Builder::new()
            .build()
            .expect("DEFAULT format must be valid")
    })
}

/// Microsoft Excel format.
pub fn excel_format() -> &'static CsvFormat {
    EXCEL_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .set_trailing_data(true)
            .set_lenient_eof(true)
            .build()
            .expect("EXCEL format must be valid")
    })
}

/// Default Informix UNLOAD format (pipe-delimited, backslash escape, LF line ending).
pub fn informix_unload_format() -> &'static CsvFormat {
    INFORMIX_UNLOAD_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_delimiter_char(constants::PIPE)
            .set_escape_char(constants::BACKSLASH)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .build()
            .expect("INFORMIX_UNLOAD format must be valid")
    })
}

/// Informix CSV UNLOAD format (comma-delimited, no escape, LF line ending).
pub fn informix_unload_csv_format() -> &'static CsvFormat {
    INFORMIX_UNLOAD_CSV_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_delimiter_char(',')
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .build()
            .expect("INFORMIX_UNLOAD_CSV format must be valid")
    })
}

/// MongoDB CSV export format.
pub fn mongodb_csv_format() -> &'static CsvFormat {
    MONGODB_CSV_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_delimiter_char(',')
            .set_escape_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_mode(Some(QuoteMode::Minimal))
            .build()
            .expect("MONGODB_CSV format must be valid")
    })
}

/// MongoDB TSV export format.
pub fn mongodb_tsv_format() -> &'static CsvFormat {
    MONGODB_TSV_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_skip_header_record(false)
            .build()
            .expect("MONGODB_TSV format must be valid")
    })
}

/// MySQL SELECT INTO OUTFILE / LOAD DATA INFILE format.
pub fn mysql_format() -> &'static CsvFormat {
    MYSQL_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .set_record_separator_char(constants::LF)
            .set_null_string(Some(constants::SQL_NULL_STRING))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .expect("MYSQL format must be valid")
    })
}

/// Oracle SQL*Loader format.
pub fn oracle_format() -> &'static CsvFormat {
    ORACLE_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_delimiter_char(',')
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_null_string(Some(constants::SQL_NULL_STRING))
            .set_trim(true)
            .set_record_separator(Some("\n"))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .build()
            .expect("ORACLE format must be valid")
    })
}

/// PostgreSQL CSV COPY format.
pub fn postgresql_csv_format() -> &'static CsvFormat {
    POSTGRESQL_CSV_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_delimiter_char(',')
            .set_escape(None)
            .set_ignore_empty_lines(false)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .set_null_string(Some(constants::EMPTY))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .expect("POSTGRESQL_CSV format must be valid")
    })
}

/// PostgreSQL Text COPY format.
pub fn postgresql_text_format() -> &'static CsvFormat {
    POSTGRESQL_TEXT_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .set_record_separator_char(constants::LF)
            .set_null_string(Some(constants::SQL_NULL_STRING))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .expect("POSTGRESQL_TEXT format must be valid")
    })
}

/// RFC 4180 comma-separated format (no empty line skipping).
pub fn rfc4180_format() -> &'static CsvFormat {
    RFC4180_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .build()
            .expect("RFC4180 format must be valid")
    })
}

/// Tab-delimited format.
pub fn tdf_format() -> &'static CsvFormat {
    TDF_FORMAT.get_or_init(|| {
        default_format()
            .builder()
            .set_delimiter_char(constants::TAB)
            .set_ignore_surrounding_spaces(true)
            .build()
            .expect("TDF format must be valid")
    })
}

/// Predefined format variants, mirroring Java's `CSVFormat.Predefined` enum.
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
    TDF,
}

impl Predefined {
    pub fn get_format(&self) -> &'static CsvFormat {
        match self {
            Predefined::Default => default_format(),
            Predefined::Excel => excel_format(),
            Predefined::InformixUnload => informix_unload_format(),
            Predefined::InformixUnloadCsv => informix_unload_csv_format(),
            Predefined::MongoDBCsv => mongodb_csv_format(),
            Predefined::MongoDBTsv => mongodb_tsv_format(),
            Predefined::MySQL => mysql_format(),
            Predefined::Oracle => oracle_format(),
            Predefined::PostgreSQLCsv => postgresql_csv_format(),
            Predefined::PostgreSQLText => postgresql_text_format(),
            Predefined::RFC4180 => rfc4180_format(),
            Predefined::TDF => tdf_format(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- DEFAULT ----
    #[test]
    fn default_delimiter() {
        assert_eq!(default_format().get_delimiter(), ",");
    }

    #[test]
    fn default_quote_character() {
        assert_eq!(default_format().get_quote_character(), Some('"'));
    }

    #[test]
    fn default_record_separator() {
        assert_eq!(default_format().get_record_separator(), Some("\r\n"));
    }

    #[test]
    fn default_ignore_empty_lines() {
        assert!(default_format().get_ignore_empty_lines());
    }

    #[test]
    fn default_duplicate_header_mode() {
        assert_eq!(
            default_format().get_duplicate_header_mode(),
            Some(DuplicateHeaderMode::AllowAll)
        );
    }

    #[test]
    fn default_no_escape() {
        assert!(!default_format().is_escape_character_set());
    }

    #[test]
    fn default_no_comment_marker() {
        assert!(!default_format().is_comment_marker_set());
    }

    #[test]
    fn default_no_null_string() {
        assert!(!default_format().is_null_string_set());
    }

    // ---- EXCEL ----
    #[test]
    fn excel_delimiter() {
        assert_eq!(excel_format().get_delimiter(), ",");
    }

    #[test]
    fn excel_ignore_empty_lines_false() {
        assert!(!excel_format().get_ignore_empty_lines());
    }

    #[test]
    fn excel_allow_missing_column_names() {
        assert!(excel_format().get_allow_missing_column_names());
    }

    #[test]
    fn excel_trailing_data() {
        assert!(excel_format().get_trailing_data());
    }

    #[test]
    fn excel_lenient_eof() {
        assert!(excel_format().get_lenient_eof());
    }

    #[test]
    fn excel_quote_character() {
        assert_eq!(excel_format().get_quote_character(), Some('"'));
    }

    #[test]
    fn excel_record_separator() {
        assert_eq!(excel_format().get_record_separator(), Some("\r\n"));
    }

    // ---- INFORMIX_UNLOAD ----
    #[test]
    fn informix_unload_delimiter() {
        assert_eq!(informix_unload_format().get_delimiter(), "|");
    }

    #[test]
    fn informix_unload_escape() {
        assert_eq!(informix_unload_format().get_escape_character(), Some('\\'));
    }

    #[test]
    fn informix_unload_quote() {
        assert_eq!(informix_unload_format().get_quote_character(), Some('"'));
    }

    #[test]
    fn informix_unload_record_separator() {
        assert_eq!(informix_unload_format().get_record_separator(), Some("\n"));
    }

    // ---- INFORMIX_UNLOAD_CSV ----
    #[test]
    fn informix_unload_csv_delimiter() {
        assert_eq!(informix_unload_csv_format().get_delimiter(), ",");
    }

    #[test]
    fn informix_unload_csv_no_escape() {
        assert!(!informix_unload_csv_format().is_escape_character_set());
    }

    #[test]
    fn informix_unload_csv_quote() {
        assert_eq!(informix_unload_csv_format().get_quote_character(), Some('"'));
    }

    #[test]
    fn informix_unload_csv_record_separator() {
        assert_eq!(
            informix_unload_csv_format().get_record_separator(),
            Some("\n")
        );
    }

    // ---- MONGODB_CSV ----
    #[test]
    fn mongodb_csv_delimiter() {
        assert_eq!(mongodb_csv_format().get_delimiter(), ",");
    }

    #[test]
    fn mongodb_csv_escape() {
        assert_eq!(mongodb_csv_format().get_escape_character(), Some('"'));
    }

    #[test]
    fn mongodb_csv_quote() {
        assert_eq!(mongodb_csv_format().get_quote_character(), Some('"'));
    }

    #[test]
    fn mongodb_csv_quote_mode() {
        assert_eq!(mongodb_csv_format().get_quote_mode(), Some(QuoteMode::Minimal));
    }

    // ---- MONGODB_TSV ----
    #[test]
    fn mongodb_tsv_delimiter() {
        assert_eq!(mongodb_tsv_format().get_delimiter(), "\t");
    }

    #[test]
    fn mongodb_tsv_escape() {
        assert_eq!(mongodb_tsv_format().get_escape_character(), Some('"'));
    }

    #[test]
    fn mongodb_tsv_quote() {
        assert_eq!(mongodb_tsv_format().get_quote_character(), Some('"'));
    }

    #[test]
    fn mongodb_tsv_quote_mode() {
        assert_eq!(
            mongodb_tsv_format().get_quote_mode(),
            Some(QuoteMode::Minimal)
        );
    }

    #[test]
    fn mongodb_tsv_skip_header_record() {
        assert!(!mongodb_tsv_format().get_skip_header_record());
    }

    // ---- MYSQL ----
    #[test]
    fn mysql_delimiter() {
        assert_eq!(mysql_format().get_delimiter(), "\t");
    }

    #[test]
    fn mysql_escape() {
        assert_eq!(mysql_format().get_escape_character(), Some('\\'));
    }

    #[test]
    fn mysql_ignore_empty_lines_false() {
        assert!(!mysql_format().get_ignore_empty_lines());
    }

    #[test]
    fn mysql_no_quote_char() {
        assert!(!mysql_format().is_quote_character_set());
    }

    #[test]
    fn mysql_record_separator() {
        assert_eq!(mysql_format().get_record_separator(), Some("\n"));
    }

    #[test]
    fn mysql_null_string() {
        assert_eq!(mysql_format().get_null_string(), Some("\\N"));
    }

    #[test]
    fn mysql_quote_mode() {
        assert_eq!(mysql_format().get_quote_mode(), Some(QuoteMode::AllNonNull));
    }

    // ---- ORACLE ----
    #[test]
    fn oracle_delimiter() {
        assert_eq!(oracle_format().get_delimiter(), ",");
    }

    #[test]
    fn oracle_escape() {
        assert_eq!(oracle_format().get_escape_character(), Some('\\'));
    }

    #[test]
    fn oracle_ignore_empty_lines_false() {
        assert!(!oracle_format().get_ignore_empty_lines());
    }

    #[test]
    fn oracle_quote() {
        assert_eq!(oracle_format().get_quote_character(), Some('"'));
    }

    #[test]
    fn oracle_null_string() {
        assert_eq!(oracle_format().get_null_string(), Some("\\N"));
    }

    #[test]
    fn oracle_trim() {
        assert!(oracle_format().get_trim());
    }

    #[test]
    fn oracle_quote_mode() {
        assert_eq!(oracle_format().get_quote_mode(), Some(QuoteMode::Minimal));
    }

    // ---- POSTGRESQL_CSV ----
    #[test]
    fn postgresql_csv_delimiter() {
        assert_eq!(postgresql_csv_format().get_delimiter(), ",");
    }

    #[test]
    fn postgresql_csv_no_escape() {
        assert!(!postgresql_csv_format().is_escape_character_set());
    }

    #[test]
    fn postgresql_csv_ignore_empty_lines_false() {
        assert!(!postgresql_csv_format().get_ignore_empty_lines());
    }

    #[test]
    fn postgresql_csv_quote() {
        assert_eq!(postgresql_csv_format().get_quote_character(), Some('"'));
    }

    #[test]
    fn postgresql_csv_record_separator() {
        assert_eq!(postgresql_csv_format().get_record_separator(), Some("\n"));
    }

    #[test]
    fn postgresql_csv_null_string() {
        assert_eq!(postgresql_csv_format().get_null_string(), Some(""));
    }

    #[test]
    fn postgresql_csv_quote_mode() {
        assert_eq!(
            postgresql_csv_format().get_quote_mode(),
            Some(QuoteMode::AllNonNull)
        );
    }

    // ---- POSTGRESQL_TEXT ----
    #[test]
    fn postgresql_text_delimiter() {
        assert_eq!(postgresql_text_format().get_delimiter(), "\t");
    }

    #[test]
    fn postgresql_text_escape() {
        assert_eq!(postgresql_text_format().get_escape_character(), Some('\\'));
    }

    #[test]
    fn postgresql_text_no_quote_char() {
        assert!(!postgresql_text_format().is_quote_character_set());
    }

    #[test]
    fn postgresql_text_record_separator() {
        assert_eq!(postgresql_text_format().get_record_separator(), Some("\n"));
    }

    #[test]
    fn postgresql_text_null_string() {
        assert_eq!(postgresql_text_format().get_null_string(), Some("\\N"));
    }

    #[test]
    fn postgresql_text_quote_mode() {
        assert_eq!(
            postgresql_text_format().get_quote_mode(),
            Some(QuoteMode::AllNonNull)
        );
    }

    // ---- RFC4180 ----
    #[test]
    fn rfc4180_delimiter() {
        assert_eq!(rfc4180_format().get_delimiter(), ",");
    }

    #[test]
    fn rfc4180_quote() {
        assert_eq!(rfc4180_format().get_quote_character(), Some('"'));
    }

    #[test]
    fn rfc4180_record_separator() {
        assert_eq!(rfc4180_format().get_record_separator(), Some("\r\n"));
    }

    #[test]
    fn rfc4180_ignore_empty_lines_false() {
        assert!(!rfc4180_format().get_ignore_empty_lines());
    }

    // ---- TDF ----
    #[test]
    fn tdf_delimiter() {
        assert_eq!(tdf_format().get_delimiter(), "\t");
    }

    #[test]
    fn tdf_ignore_surrounding_spaces() {
        assert!(tdf_format().get_ignore_surrounding_spaces());
    }

    #[test]
    fn tdf_quote() {
        assert_eq!(tdf_format().get_quote_character(), Some('"'));
    }

    // ---- Predefined enum ----
    #[test]
    fn predefined_get_format_default() {
        assert_eq!(Predefined::Default.get_format().get_delimiter(), ",");
    }

    #[test]
    fn predefined_get_format_excel() {
        assert!(!Predefined::Excel.get_format().get_ignore_empty_lines());
    }

    #[test]
    fn predefined_get_format_mysql() {
        assert_eq!(Predefined::MySQL.get_format().get_delimiter(), "\t");
    }

    #[test]
    fn predefined_all_variants_exist() {
        let all = [
            Predefined::Default,
            Predefined::Excel,
            Predefined::InformixUnload,
            Predefined::InformixUnloadCsv,
            Predefined::MongoDBCsv,
            Predefined::MongoDBTsv,
            Predefined::MySQL,
            Predefined::Oracle,
            Predefined::PostgreSQLCsv,
            Predefined::PostgreSQLText,
            Predefined::RFC4180,
            Predefined::TDF,
        ];
        assert_eq!(all.len(), 12);
    }

    // ---- Builder tests ----
    #[test]
    fn builder_from_format_roundtrip() {
        let fmt = Builder::new()
            .set_delimiter_char(';')
            .set_ignore_empty_lines(false)
            .build()
            .unwrap();
        let fmt2 = fmt.builder().build().unwrap();
        assert_eq!(fmt, fmt2);
    }

    #[test]
    fn builder_null_string_quoted() {
        let fmt = Builder::new()
            .set_null_string(Some("NULL"))
            .build()
            .unwrap();
        assert_eq!(fmt.get_null_string(), Some("NULL"));
        assert_eq!(fmt.get_quoted_null_string(), Some("\"NULL\""));
    }

    #[test]
    fn validate_rejects_quote_equals_delimiter() {
        let result = Builder::new()
            .set_delimiter_char(',')
            .set_quote_char(',')
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn validate_rejects_none_without_escape() {
        let result = Builder::new()
            .set_quote(None)
            .set_quote_mode(Some(QuoteMode::None))
            .build();
        assert!(result.is_err());
    }
}
