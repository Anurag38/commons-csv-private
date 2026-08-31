use std::collections::HashSet;
use std::io;
use crate::constants;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;

// ─── CSVFormat ────────────────────────────────────────────────────────────────

/// Specifies the format of a CSV file for parsing and writing (mirrors CSVFormat.java).
#[derive(Debug, Clone, PartialEq)]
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
    // ── Factory ──────────────────────────────────────────────────────────────

    /// Returns a builder initialized from DEFAULT format settings.
    pub fn builder() -> CsvFormatBuilder {
        CsvFormatBuilder::default()
    }

    /// Creates a new format with only the delimiter set (all other fields at defaults/false/null).
    pub fn new_format(delimiter: char) -> Result<CsvFormat, CsvError> {
        let mut b = CsvFormatBuilder::empty();
        b.delimiter = delimiter.to_string();
        let fmt = b.get();
        fmt.validate()?;
        Ok(fmt)
    }

    /// Looks up a predefined format by name (e.g. "DEFAULT", "EXCEL", …).
    pub fn value_of(name: &str) -> Result<CsvFormat, CsvError> {
        match name {
            "Default" | "DEFAULT" => Ok(default_format()),
            "Excel" | "EXCEL" => Ok(excel_format()),
            "InformixUnload" | "INFORMIX_UNLOAD" => Ok(informix_unload_format()),
            "InformixUnloadCsv" | "INFORMIX_UNLOAD_CSV" => Ok(informix_unload_csv_format()),
            "MongoDBCsv" | "MongodbCsv" | "MONGODB_CSV" => Ok(mongodb_csv_format()),
            "MongoDBTsv" | "MongodbTsv" | "MONGODB_TSV" => Ok(mongodb_tsv_format()),
            "MySQL" | "Mysql" | "MYSQL" => Ok(mysql_format()),
            "Oracle" | "ORACLE" => Ok(oracle_format()),
            "PostgreSQLCsv" | "PostgresqlCsv" | "POSTGRESQL_CSV" => Ok(postgresql_csv_format()),
            "PostgreSQLText" | "PostgresqlText" | "POSTGRESQL_TEXT" => Ok(postgresql_text_format()),
            "RFC4180" => Ok(rfc4180_format()),
            "TDF" => Ok(tdf_format()),
            _ => Err(CsvError::InvalidConfig(format!("Unknown predefined format: {}", name))),
        }
    }

    // ── Getters ───────────────────────────────────────────────────────────────

    pub fn allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    /// Returns first char of delimiter (deprecated; use delimiter_string() for multi-char).
    pub fn delimiter(&self) -> char {
        self.delimiter.chars().next().unwrap_or(',')
    }

    pub fn delimiter_string(&self) -> &str {
        &self.delimiter
    }

    pub fn duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    pub fn escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    pub fn header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    pub fn headers(&self) -> Option<&[String]> {
        self.headers.as_deref()
    }

    pub fn ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn max_rows(&self) -> i64 {
        self.max_rows
    }

    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    pub fn quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    pub fn quoted_null_string(&self) -> Option<&str> {
        self.quoted_null_string.as_deref()
    }

    pub fn quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn trim(&self) -> bool {
        self.trim
    }

    // ── Helper methods ────────────────────────────────────────────────────────

    /// Trims the value if trim is enabled.
    pub fn trim_value<'a>(&self, value: &'a str) -> &'a str {
        if self.trim { value.trim_matches(|c: char| c <= ' ') } else { value }
    }

    /// Returns true if max_rows limiting is active (max_rows > 0).
    pub fn use_max_rows(&self) -> bool {
        self.max_rows > 0
    }

    /// Returns true if the given row number should be processed.
    pub fn use_row(&self, row_num: i64) -> bool {
        !self.use_max_rows() || row_num <= self.max_rows
    }

    /// Returns a new builder initialized from this format.
    pub fn to_builder(&self) -> CsvFormatBuilder {
        CsvFormatBuilder::from_format(self)
    }

    // ── Parse / print entry points (bodies in parser.rs / format_print.rs) ──

    /// Parses the given reader into a CSVParser.
    pub fn parse<R: io::Read>(&self, reader: R) -> Result<crate::parser::CsvParser<std::io::BufReader<R>>, CsvError> {
        crate::parser::CsvParser::new(std::io::BufReader::new(reader), self.clone())
    }

    /// Validates the format configuration; returns Err if inconsistent.
    pub fn validate(&self) -> Result<(), CsvError> {
        // quote == delimiter
        if let Some(q) = self.quote_character {
            if self.delimiter.contains(q) {
                return Err(CsvError::InvalidConfig(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')", q
                )));
            }
        }
        // escape in delimiter
        if let Some(e) = self.escape_character {
            if self.delimiter.contains(e) {
                return Err(CsvError::InvalidConfig(format!(
                    "The escape character and the delimiter cannot be the same ('{}')", e
                )));
            }
        }
        // comment in delimiter
        if let Some(c) = self.comment_marker {
            if self.delimiter.contains(c) {
                return Err(CsvError::InvalidConfig(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')", c
                )));
            }
        }
        // quote == comment
        if let (Some(q), Some(c)) = (self.quote_character, self.comment_marker) {
            if q == c {
                return Err(CsvError::InvalidConfig(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')", c
                )));
            }
        }
        // escape == comment
        if let (Some(e), Some(c)) = (self.escape_character, self.comment_marker) {
            if e == c {
                return Err(CsvError::InvalidConfig(format!(
                    "The comment start and the escape character cannot be the same ('{}')", c
                )));
            }
        }
        // QuoteMode::None requires escape
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err(CsvError::InvalidConfig(
                "Quote mode set to NONE but no escape character is set".to_string()
            ));
        }
        // Duplicate header validation
        if let Some(ref hdrs) = self.headers {
            if self.duplicate_header_mode != DuplicateHeaderMode::AllowAll {
                let empty_dups_allowed = self.duplicate_header_mode == DuplicateHeaderMode::AllowEmpty;
                let mut seen: HashSet<String> = HashSet::with_capacity(hdrs.len());
                for header in hdrs {
                    let blank = header.trim().is_empty();
                    let key = if blank { String::new() } else { header.clone() };
                    let already_present = !seen.insert(key);
                    if already_present && !(blank && empty_dups_allowed) {
                        return Err(CsvError::DuplicateHeader(format!(
                            "The header contains a duplicate name: \"{}\" in {:?}. \
                             If this is valid then use CsvFormatBuilder::set_duplicate_header_mode().",
                            header, hdrs
                        )));
                    }
                }
            }
        }
        Ok(())
    }
}

// ─── CsvFormatBuilder ─────────────────────────────────────────────────────────

/// Builder for CsvFormat (mirrors CSVFormat.Builder in Java).
#[derive(Debug, Clone)]
pub struct CsvFormatBuilder {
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

impl CsvFormatBuilder {
    /// Creates a completely empty builder (only delimiter set, everything else false/null).
    fn empty() -> Self {
        CsvFormatBuilder {
            allow_missing_column_names: false,
            auto_flush: false,
            comment_marker: None,
            delimiter: constants::COMMA.to_string(),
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
}

impl Default for CsvFormatBuilder {
    /// Creates DEFAULT format builder:
    /// delimiter=',', quote='"', recordSeparator="\r\n", ignoreEmptyLines=true, duplicateHeaderMode=ALLOW_ALL.
    fn default() -> Self {
        CsvFormatBuilder {
            allow_missing_column_names: false,
            auto_flush: false,
            comment_marker: None,
            delimiter: constants::COMMA.to_string(),
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            escape_character: None,
            header_comments: None,
            headers: None,
            ignore_empty_lines: true,
            ignore_header_case: false,
            ignore_surrounding_spaces: false,
            lenient_eof: false,
            max_rows: 0,
            null_string: None,
            quote_character: Some(constants::DOUBLE_QUOTE_CHAR),
            quoted_null_string: None,
            quote_mode: None,
            record_separator: Some(constants::CRLF.to_string()),
            skip_header_record: false,
            trailing_data: false,
            trailing_delimiter: false,
            trim: false,
        }
    }
}

impl CsvFormatBuilder {
    /// Creates a new builder from an existing format.
    pub fn from_format(fmt: &CsvFormat) -> Self {
        CsvFormatBuilder {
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

    /// Computes quoted_null_string from current quote_character and null_string.
    /// Uses DOUBLE_QUOTE_CHAR as fallback when quote_character is None (matches Java behavior).
    fn compute_quoted_null_string(&self) -> Option<String> {
        self.null_string.as_ref().map(|n| {
            let q = self.quote_character.unwrap_or(constants::DOUBLE_QUOTE_CHAR);
            format!("{}{}{}", q, n, q)
        })
    }

    /// Builds the CsvFormat, running validation.
    pub fn build(self) -> Result<CsvFormat, CsvError> {
        let fmt = self.get();
        fmt.validate()?;
        Ok(fmt)
    }

    /// Builds without validation (used internally by predefined constants).
    pub fn get(self) -> CsvFormat {
        let quoted_null_string = self.quoted_null_string.clone()
            .or_else(|| self.compute_quoted_null_string());
        CsvFormat {
            allow_missing_column_names: self.allow_missing_column_names,
            auto_flush: self.auto_flush,
            comment_marker: self.comment_marker,
            delimiter: self.delimiter,
            duplicate_header_mode: self.duplicate_header_mode,
            escape_character: self.escape_character,
            header_comments: self.header_comments,
            headers: self.headers,
            ignore_empty_lines: self.ignore_empty_lines,
            ignore_header_case: self.ignore_header_case,
            ignore_surrounding_spaces: self.ignore_surrounding_spaces,
            lenient_eof: self.lenient_eof,
            max_rows: self.max_rows,
            null_string: self.null_string,
            quote_character: self.quote_character,
            quoted_null_string,
            quote_mode: self.quote_mode,
            record_separator: self.record_separator,
            skip_header_record: self.skip_header_record,
            trailing_data: self.trailing_data,
            trailing_delimiter: self.trailing_delimiter,
            trim: self.trim,
        }
    }

    // ── Setters ───────────────────────────────────────────────────────────────

    /// Deprecated: use set_duplicate_header_mode instead.
    pub fn set_allow_duplicate_header_names(self, allow: bool) -> Self {
        let mode = if allow {
            DuplicateHeaderMode::AllowAll
        } else {
            DuplicateHeaderMode::AllowEmpty
        };
        self.set_duplicate_header_mode(mode)
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v;
        self
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.auto_flush = v;
        self
    }

    pub fn set_comment_marker(mut self, v: Option<char>) -> Self {
        self.comment_marker = v;
        self
    }

    pub fn set_delimiter(mut self, v: impl Into<String>) -> Self {
        self.delimiter = v.into();
        self
    }

    pub fn set_duplicate_header_mode(mut self, v: DuplicateHeaderMode) -> Self {
        self.duplicate_header_mode = v;
        self
    }

    pub fn set_escape(mut self, v: Option<char>) -> Self {
        self.escape_character = v;
        self
    }

    /// Sets headers. Pass None to disable, Some(vec![]) for auto-detect from file,
    /// Some(vec!["col1","col2",...]) to specify explicitly.
    pub fn set_header(mut self, v: Option<Vec<String>>) -> Self {
        self.headers = v;
        self
    }

    pub fn set_header_comments(mut self, v: Option<Vec<String>>) -> Self {
        self.header_comments = v;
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

    /// Sets the null string and recomputes quoted_null_string.
    pub fn set_null_string(mut self, v: Option<String>) -> Self {
        self.null_string = v;
        self.quoted_null_string = self.compute_quoted_null_string();
        self
    }

    /// Sets the quote character and recomputes quoted_null_string.
    pub fn set_quote(mut self, v: Option<char>) -> Self {
        self.quote_character = v;
        self.quoted_null_string = self.compute_quoted_null_string();
        self
    }

    pub fn set_quote_mode(mut self, v: Option<QuoteMode>) -> Self {
        self.quote_mode = v;
        self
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
}

// ─── Predefined formats ───────────────────────────────────────────────────────

/// Predefined format enum (mirrors CSVFormat.Predefined in Java).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Predefined {
    Default,
    Excel,
    InformixUnload,
    InformixUnloadCsv,
    MongodbCsv,
    MongodbTsv,
    Mysql,
    Oracle,
    PostgresqlCsv,
    PostgresqlText,
    Rfc4180,
    Tdf,
}

impl Predefined {
    pub fn format(self) -> CsvFormat {
        match self {
            Predefined::Default => default_format(),
            Predefined::Excel => excel_format(),
            Predefined::InformixUnload => informix_unload_format(),
            Predefined::InformixUnloadCsv => informix_unload_csv_format(),
            Predefined::MongodbCsv => mongodb_csv_format(),
            Predefined::MongodbTsv => mongodb_tsv_format(),
            Predefined::Mysql => mysql_format(),
            Predefined::Oracle => oracle_format(),
            Predefined::PostgresqlCsv => postgresql_csv_format(),
            Predefined::PostgresqlText => postgresql_text_format(),
            Predefined::Rfc4180 => rfc4180_format(),
            Predefined::Tdf => tdf_format(),
        }
    }
}

// ─── 12 predefined format constructors ───────────────────────────────────────

/// DEFAULT: delimiter=',', quote='"', recordSeparator="\r\n", ignoreEmptyLines=true,
/// duplicateHeaderMode=ALLOW_ALL.
pub fn default_format() -> CsvFormat {
    CsvFormatBuilder::default().get()
}

/// EXCEL: DEFAULT + ignoreEmptyLines=false, allowMissingColumnNames=true,
/// trailingData=true, lenientEof=true.
pub fn excel_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_ignore_empty_lines(false)
        .set_allow_missing_column_names(true)
        .set_trailing_data(true)
        .set_lenient_eof(true)
        .get()
}

/// INFORMIX_UNLOAD: DEFAULT + delimiter='|', escape='\\', quote='"', recordSeparator='\n'.
pub fn informix_unload_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_delimiter(constants::PIPE.to_string())
        .set_escape(Some(constants::BACKSLASH))
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_record_separator(Some(constants::LF.to_string()))
        .get()
}

/// INFORMIX_UNLOAD_CSV: DEFAULT + delimiter=',', quote='"', recordSeparator='\n'.
pub fn informix_unload_csv_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_delimiter(constants::COMMA.to_string())
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_record_separator(Some(constants::LF.to_string()))
        .get()
}

/// MONGODB_CSV: DEFAULT + delimiter=',', escape='"', quote='"', quoteMode=MINIMAL.
pub fn mongodb_csv_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_delimiter(constants::COMMA.to_string())
        .set_escape(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_quote_mode(Some(QuoteMode::Minimal))
        .get()
}

/// MONGODB_TSV: DEFAULT + delimiter='\t', escape='"', quote='"', quoteMode=MINIMAL,
/// skipHeaderRecord=false.
pub fn mongodb_tsv_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_delimiter(constants::TAB.to_string())
        .set_escape(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_quote_mode(Some(QuoteMode::Minimal))
        .set_skip_header_record(false)
        .get()
}

/// MYSQL: DEFAULT + delimiter='\t', escape='\\', ignoreEmptyLines=false, quote=null,
/// recordSeparator='\n', nullString="\\N", quoteMode=ALL_NON_NULL.
pub fn mysql_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_delimiter(constants::TAB.to_string())
        .set_escape(Some(constants::BACKSLASH))
        .set_ignore_empty_lines(false)
        .set_quote(None)
        .set_record_separator(Some(constants::LF.to_string()))
        .set_null_string(Some(constants::SQL_NULL_STRING.to_string()))
        .set_quote_mode(Some(QuoteMode::AllNonNull))
        .get()
}

/// ORACLE: DEFAULT + delimiter=',', escape='\\', ignoreEmptyLines=false, quote='"',
/// nullString="\\N", trim=true, recordSeparator=System.lineSeparator(), quoteMode=MINIMAL.
pub fn oracle_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_delimiter(constants::COMMA.to_string())
        .set_escape(Some(constants::BACKSLASH))
        .set_ignore_empty_lines(false)
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_null_string(Some(constants::SQL_NULL_STRING.to_string()))
        .set_trim(true)
        .set_record_separator(Some(line_separator()))
        .set_quote_mode(Some(QuoteMode::Minimal))
        .get()
}

/// POSTGRESQL_CSV: DEFAULT + delimiter=',', escape=null, ignoreEmptyLines=false, quote='"',
/// recordSeparator='\n', nullString="", quoteMode=ALL_NON_NULL.
pub fn postgresql_csv_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_delimiter(constants::COMMA.to_string())
        .set_escape(None)
        .set_ignore_empty_lines(false)
        .set_quote(Some(constants::DOUBLE_QUOTE_CHAR))
        .set_record_separator(Some(constants::LF.to_string()))
        .set_null_string(Some(constants::EMPTY.to_string()))
        .set_quote_mode(Some(QuoteMode::AllNonNull))
        .get()
}

/// POSTGRESQL_TEXT: DEFAULT + delimiter='\t', escape='\\', ignoreEmptyLines=false, quote=null,
/// recordSeparator='\n', nullString="\\N", quoteMode=ALL_NON_NULL.
pub fn postgresql_text_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_delimiter(constants::TAB.to_string())
        .set_escape(Some(constants::BACKSLASH))
        .set_ignore_empty_lines(false)
        .set_quote(None)
        .set_record_separator(Some(constants::LF.to_string()))
        .set_null_string(Some(constants::SQL_NULL_STRING.to_string()))
        .set_quote_mode(Some(QuoteMode::AllNonNull))
        .get()
}

/// RFC4180: DEFAULT + ignoreEmptyLines=false.
pub fn rfc4180_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_ignore_empty_lines(false)
        .get()
}

/// TDF: DEFAULT + delimiter='\t', ignoreSurroundingSpaces=true.
pub fn tdf_format() -> CsvFormat {
    CsvFormatBuilder::from_format(&default_format())
        .set_delimiter(constants::TAB.to_string())
        .set_ignore_surrounding_spaces(true)
        .get()
}

// ─── helpers ──────────────────────────────────────────────────────────────────

#[inline]
fn line_separator() -> String {
    #[cfg(windows)]
    return constants::CRLF.to_string();
    #[cfg(not(windows))]
    return constants::LF.to_string();
}
