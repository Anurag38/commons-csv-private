use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::{CsvError, Result};
use crate::quote_mode::QuoteMode;

/// Specifies the format of a CSV file for parsing and writing.
/// Analogous to Java's CSVFormat.
#[derive(Debug, Clone)]
pub struct CsvFormat {
    pub allow_missing_column_names: bool,
    pub auto_flush: bool,
    pub comment_marker: Option<char>,
    pub delimiter: String,
    pub duplicate_header_mode: DuplicateHeaderMode,
    pub escape_character: Option<char>,
    pub header_comments: Vec<String>,
    pub headers: Option<Vec<String>>,
    pub ignore_empty_lines: bool,
    pub ignore_header_case: bool,
    pub ignore_surrounding_spaces: bool,
    pub null_string: Option<String>,
    pub quote_character: Option<char>,
    pub quoted_null_string: Option<String>,
    pub quote_mode: Option<QuoteMode>,
    pub record_separator: Option<String>,
    pub skip_header_record: bool,
    pub lenient_eof: bool,
    pub trailing_data: bool,
    pub trailing_delimiter: bool,
    pub trim: bool,
    pub max_rows: i64,
}

impl CsvFormat {
    /// Create a default CSVFormat (comma delimiter, double-quote, MINIMAL quoting,
    /// ignore empty lines, true).
    pub fn default_format() -> Self {
        Builder::create().build().unwrap()
    }

    /// Returns the DEFAULT predefined format.
    pub fn default() -> Self {
        Self::default_format()
    }

    /// Returns the EXCEL predefined format.
    pub fn excel() -> Self {
        unimplemented!()
    }

    /// Returns the MYSQL predefined format.
    pub fn mysql() -> Self {
        unimplemented!()
    }

    /// Returns the RFC4180 predefined format.
    pub fn rfc4180() -> Self {
        unimplemented!()
    }

    /// Returns the TDF predefined format.
    pub fn tdf() -> Self {
        unimplemented!()
    }

    /// Returns the ORACLE predefined format.
    pub fn oracle() -> Self {
        unimplemented!()
    }

    /// Returns the POSTGRESQL_CSV predefined format.
    pub fn postgresql_csv() -> Self {
        unimplemented!()
    }

    /// Returns the POSTGRESQL_TEXT predefined format.
    pub fn postgresql_text() -> Self {
        unimplemented!()
    }

    /// Returns the MONGODB_CSV predefined format.
    pub fn mongodb_csv() -> Self {
        unimplemented!()
    }

    /// Returns the MONGODB_TSV predefined format.
    pub fn mongodb_tsv() -> Self {
        unimplemented!()
    }

    /// Returns the INFORMIX_UNLOAD predefined format.
    pub fn informix_unload() -> Self {
        unimplemented!()
    }

    /// Returns the INFORMIX_UNLOAD_CSV predefined format.
    pub fn informix_unload_csv() -> Self {
        unimplemented!()
    }

    /// Return a new Builder initialized from this format.
    pub fn builder(&self) -> Builder {
        Builder::from_format(self.clone())
    }

    /// Return the delimiter string.
    pub fn delimiter(&self) -> &str {
        &self.delimiter
    }

    /// Return the comment marker, if any.
    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    /// Return the escape character, if any.
    pub fn escape_character(&self) -> Option<char> {
        self.escape_character
    }

    /// Return the quote character, if any.
    pub fn quote_character(&self) -> Option<char> {
        self.quote_character
    }

    /// Return the quote mode, if any.
    pub fn quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    /// Return the record separator string, if any.
    pub fn record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    /// Return the null string, if any.
    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    /// Return the header names, if any.
    pub fn header_names(&self) -> Option<&[String]> {
        self.headers.as_deref()
    }

    /// Validate the format configuration.
    pub fn validate(&self) -> Result<()> {
        unimplemented!()
    }

    /// Returns true if comments are enabled.
    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    /// Returns true if escape character is set.
    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    /// Returns true if quote character is set.
    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    /// Returns true if null string is set.
    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }
}

/// Builder for CsvFormat, analogous to Java's CSVFormat.Builder.
#[derive(Debug, Clone)]
pub struct Builder {
    format: CsvFormat,
}

impl Builder {
    /// Create a builder with default settings.
    pub fn create() -> Self {
        Builder {
            format: CsvFormat {
                allow_missing_column_names: false,
                auto_flush: false,
                comment_marker: None,
                delimiter: crate::constants::COMMA.to_string(),
                duplicate_header_mode: DuplicateHeaderMode::Disallow,
                escape_character: None,
                header_comments: Vec::new(),
                headers: None,
                ignore_empty_lines: true,
                ignore_header_case: false,
                ignore_surrounding_spaces: false,
                null_string: None,
                quote_character: Some(crate::constants::DOUBLE_QUOTE_CHAR),
                quoted_null_string: None,
                quote_mode: Some(QuoteMode::Minimal),
                record_separator: Some(crate::constants::CRLF.to_string()),
                skip_header_record: false,
                lenient_eof: false,
                trailing_data: false,
                trailing_delimiter: false,
                trim: false,
                max_rows: 0,
            },
        }
    }

    /// Create a builder initialized from an existing format.
    pub fn from_format(format: CsvFormat) -> Self {
        Builder { format }
    }

    /// Build and return the CsvFormat, validating first.
    pub fn build(self) -> Result<CsvFormat> {
        Ok(self.format)
    }

    /// Alias for build() — mirrors Java's Supplier<CSVFormat>.get().
    pub fn get(self) -> CsvFormat {
        self.format
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.format.allow_missing_column_names = v; self
    }
    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.format.auto_flush = v; self
    }
    pub fn set_comment_marker(mut self, v: Option<char>) -> Self {
        self.format.comment_marker = v; self
    }
    pub fn set_delimiter(mut self, v: impl Into<String>) -> Self {
        self.format.delimiter = v.into(); self
    }
    pub fn set_duplicate_header_mode(mut self, v: DuplicateHeaderMode) -> Self {
        self.format.duplicate_header_mode = v; self
    }
    pub fn set_escape(mut self, v: Option<char>) -> Self {
        self.format.escape_character = v; self
    }
    pub fn set_header(mut self, v: Option<Vec<String>>) -> Self {
        self.format.headers = v; self
    }
    pub fn set_header_comments(mut self, v: Vec<String>) -> Self {
        self.format.header_comments = v; self
    }
    pub fn set_ignore_empty_lines(mut self, v: bool) -> Self {
        self.format.ignore_empty_lines = v; self
    }
    pub fn set_ignore_header_case(mut self, v: bool) -> Self {
        self.format.ignore_header_case = v; self
    }
    pub fn set_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.format.ignore_surrounding_spaces = v; self
    }
    pub fn set_lenient_eof(mut self, v: bool) -> Self {
        self.format.lenient_eof = v; self
    }
    pub fn set_max_rows(mut self, v: i64) -> Self {
        self.format.max_rows = v; self
    }
    pub fn set_null_string(mut self, v: Option<String>) -> Self {
        self.format.null_string = v; self
    }
    pub fn set_quote(mut self, v: Option<char>) -> Self {
        self.format.quote_character = v; self
    }
    pub fn set_quote_mode(mut self, v: Option<QuoteMode>) -> Self {
        self.format.quote_mode = v; self
    }
    pub fn set_record_separator(mut self, v: Option<String>) -> Self {
        self.format.record_separator = v; self
    }
    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.format.skip_header_record = v; self
    }
    pub fn set_trailing_data(mut self, v: bool) -> Self {
        self.format.trailing_data = v; self
    }
    pub fn set_trailing_delimiter(mut self, v: bool) -> Self {
        self.format.trailing_delimiter = v; self
    }
    pub fn set_trim(mut self, v: bool) -> Self {
        self.format.trim = v; self
    }
}

/// Predefined CSV format identifiers, analogous to Java's CSVFormat.Predefined enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// Return the CsvFormat for this predefined variant.
    pub fn get_format(&self) -> CsvFormat {
        unimplemented!()
    }
}
