use crate::error::{CsvError, Result};
use crate::quote_mode::QuoteMode;
use crate::duplicate_header_mode::DuplicateHeaderMode;

/// Specifies the format of a CSV file for parsing and writing.
#[derive(Debug, Clone)]
pub struct CsvFormat {
    pub(crate) delimiter: String,
    pub(crate) quote_char: Option<char>,
    pub(crate) escape_char: Option<char>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) record_separator: Option<String>,
    pub(crate) null_string: Option<String>,
    pub(crate) headers: Option<Vec<String>>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) skip_header_record: bool,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) duplicate_header_mode: DuplicateHeaderMode,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) auto_flush: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trim: bool,
    pub(crate) lenient_eof: bool,
    pub(crate) trailing_data: bool,
    pub(crate) max_rows: i64,
}

impl CsvFormat {
    /// Creates a new Builder for this format.
    pub fn builder(&self) -> Builder {
        Builder::from_format(self.clone())
    }

    /// Creates a new default Builder.
    pub fn new_builder() -> Builder {
        Builder::create()
    }

    /// Returns the delimiter string.
    pub fn delimiter_string(&self) -> &str {
        &self.delimiter
    }

    /// Returns the first character of the delimiter.
    pub fn delimiter(&self) -> char {
        self.delimiter.chars().next().unwrap_or(',')
    }

    /// Returns the quote character, if set.
    pub fn quote_char(&self) -> Option<char> {
        self.quote_char
    }

    /// Returns the escape character, if set.
    pub fn escape_char(&self) -> Option<char> {
        self.escape_char
    }

    /// Returns the comment marker, if set.
    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    /// Returns the record separator string, if set.
    pub fn record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    /// Returns the null string representation, if set.
    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    /// Returns the header names, if set.
    pub fn headers(&self) -> Option<&[String]> {
        self.headers.as_deref()
    }

    /// Returns the header comments, if set.
    pub fn header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    /// Returns whether to skip the header record when reading.
    pub fn is_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    /// Returns whether empty lines are ignored.
    pub fn is_ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    /// Returns whether surrounding spaces are ignored.
    pub fn is_ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    /// Returns whether header case is ignored.
    pub fn is_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    /// Returns whether missing column names are allowed.
    pub fn is_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    /// Returns the duplicate header mode.
    pub fn duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    /// Returns the quote mode, if set.
    pub fn quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    /// Returns whether auto-flush is enabled.
    pub fn is_auto_flush(&self) -> bool {
        self.auto_flush
    }

    /// Returns whether a trailing delimiter is appended.
    pub fn is_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    /// Returns whether values are trimmed.
    pub fn is_trim(&self) -> bool {
        self.trim
    }

    /// Returns whether lenient EOF handling is enabled.
    pub fn is_lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    /// Returns whether trailing data is allowed.
    pub fn is_trailing_data(&self) -> bool {
        self.trailing_data
    }

    /// Returns the maximum number of rows to parse (0 = unlimited).
    pub fn max_rows(&self) -> i64 {
        self.max_rows
    }

    /// Validates this format configuration. Returns an error if misconfigured.
    pub fn validate(&self) -> Result<()> {
        todo!("validate")
    }

    /// Prints a single value to the given writer, quoting and escaping as needed.
    pub fn print_value<W: std::fmt::Write>(
        &self,
        value: &str,
        out: &mut W,
        new_record: bool,
    ) -> std::result::Result<(), std::fmt::Error> {
        todo!("print_value")
    }

    /// Prints a value with quoting.
    pub fn print_with_quotes<W: std::fmt::Write>(
        &self,
        value: &str,
        out: &mut W,
    ) -> std::result::Result<(), std::fmt::Error> {
        todo!("print_with_quotes")
    }

    /// Prints a value with escape sequences.
    pub fn print_with_escapes<W: std::fmt::Write>(
        &self,
        value: &str,
        out: &mut W,
    ) -> std::result::Result<(), std::fmt::Error> {
        todo!("print_with_escapes")
    }

    /// Returns whether comments are supported.
    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    /// Returns whether escape character is set.
    pub fn is_escape_char_set(&self) -> bool {
        self.escape_char.is_some()
    }

    /// Returns whether quote character is set.
    pub fn is_quote_char_set(&self) -> bool {
        self.quote_char.is_some()
    }

    /// Returns whether null string is set.
    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }
}

/// Predefined formats.
pub struct Predefined;

impl Predefined {
    pub fn default_format() -> CsvFormat {
        Builder::create().build_unchecked()
    }
}

/// Standard Comma Separated Value format (RFC 4180 but allows empty lines).
pub fn default_format() -> CsvFormat {
    Builder::create().build_unchecked()
}

/// RFC 4180 format.
pub fn rfc4180_format() -> CsvFormat {
    Builder::create().set_ignore_empty_lines(false).build_unchecked()
}

/// Excel format.
pub fn excel_format() -> CsvFormat {
    Builder::create()
        .set_ignore_empty_lines(false)
        .set_allow_missing_column_names(true)
        .build_unchecked()
}

/// MySQL format.
pub fn mysql_format() -> CsvFormat {
    Builder::create()
        .set_delimiter('\t')
        .set_escape_char('\\')
        .set_ignore_empty_lines(false)
        .set_quote_char_option(None)
        .build_unchecked()
}

/// TDF (tab-delimited format).
pub fn tdf_format() -> CsvFormat {
    Builder::create()
        .set_delimiter('\t')
        .set_ignore_surrounding_spaces(true)
        .build_unchecked()
}

/// Builder for CsvFormat.
#[derive(Debug, Clone)]
pub struct Builder {
    format: CsvFormat,
}

impl Builder {
    /// Creates a new default Builder.
    pub fn create() -> Self {
        Builder {
            format: CsvFormat {
                delimiter: ",".to_string(),
                quote_char: Some('"'),
                escape_char: None,
                comment_marker: None,
                record_separator: Some("\r\n".to_string()),
                null_string: None,
                headers: None,
                header_comments: None,
                skip_header_record: false,
                ignore_empty_lines: true,
                ignore_surrounding_spaces: false,
                ignore_header_case: false,
                allow_missing_column_names: false,
                duplicate_header_mode: DuplicateHeaderMode::AllowAll,
                quote_mode: Some(QuoteMode::Minimal),
                auto_flush: false,
                trailing_delimiter: false,
                trim: false,
                lenient_eof: false,
                trailing_data: false,
                max_rows: 0,
            },
        }
    }

    /// Creates a builder from an existing format.
    pub fn from_format(format: CsvFormat) -> Self {
        Builder { format }
    }

    /// Builds and validates the format.
    pub fn build(self) -> Result<CsvFormat> {
        self.format.validate()?;
        Ok(self.format)
    }

    /// Builds without validation (for predefined formats).
    pub(crate) fn build_unchecked(self) -> CsvFormat {
        self.format
    }

    /// Alias for build() matching Java's Builder.get().
    pub fn get(self) -> Result<CsvFormat> {
        self.build()
    }

    pub fn set_delimiter(mut self, delimiter: char) -> Self {
        self.format.delimiter = delimiter.to_string();
        self
    }

    pub fn set_delimiter_str(mut self, delimiter: &str) -> Self {
        self.format.delimiter = delimiter.to_string();
        self
    }

    pub fn set_quote_char(mut self, quote: char) -> Self {
        self.format.quote_char = Some(quote);
        self
    }

    pub fn set_quote_char_option(mut self, quote: Option<char>) -> Self {
        self.format.quote_char = quote;
        self
    }

    pub fn set_escape_char(mut self, escape: char) -> Self {
        self.format.escape_char = Some(escape);
        self
    }

    pub fn set_escape_char_option(mut self, escape: Option<char>) -> Self {
        self.format.escape_char = escape;
        self
    }

    pub fn set_comment_marker(mut self, marker: char) -> Self {
        self.format.comment_marker = Some(marker);
        self
    }

    pub fn set_comment_marker_option(mut self, marker: Option<char>) -> Self {
        self.format.comment_marker = marker;
        self
    }

    pub fn set_record_separator(mut self, sep: &str) -> Self {
        self.format.record_separator = Some(sep.to_string());
        self
    }

    pub fn set_null_string(mut self, null_string: &str) -> Self {
        self.format.null_string = Some(null_string.to_string());
        self
    }

    pub fn set_header(mut self, headers: Vec<String>) -> Self {
        self.format.headers = Some(headers);
        self
    }

    pub fn set_header_comments(mut self, comments: Vec<String>) -> Self {
        self.format.header_comments = Some(comments);
        self
    }

    pub fn set_skip_header_record(mut self, skip: bool) -> Self {
        self.format.skip_header_record = skip;
        self
    }

    pub fn set_ignore_empty_lines(mut self, ignore: bool) -> Self {
        self.format.ignore_empty_lines = ignore;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, ignore: bool) -> Self {
        self.format.ignore_surrounding_spaces = ignore;
        self
    }

    pub fn set_ignore_header_case(mut self, ignore: bool) -> Self {
        self.format.ignore_header_case = ignore;
        self
    }

    pub fn set_allow_missing_column_names(mut self, allow: bool) -> Self {
        self.format.allow_missing_column_names = allow;
        self
    }

    pub fn set_allow_duplicate_header_names(mut self, allow: bool) -> Self {
        self.format.duplicate_header_mode = if allow {
            DuplicateHeaderMode::AllowAll
        } else {
            DuplicateHeaderMode::Disallow
        };
        self
    }

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        self.format.duplicate_header_mode = mode;
        self
    }

    pub fn set_quote_mode(mut self, mode: QuoteMode) -> Self {
        self.format.quote_mode = Some(mode);
        self
    }

    pub fn set_quote_mode_option(mut self, mode: Option<QuoteMode>) -> Self {
        self.format.quote_mode = mode;
        self
    }

    pub fn set_auto_flush(mut self, auto_flush: bool) -> Self {
        self.format.auto_flush = auto_flush;
        self
    }

    pub fn set_trailing_delimiter(mut self, trailing: bool) -> Self {
        self.format.trailing_delimiter = trailing;
        self
    }

    pub fn set_trim(mut self, trim: bool) -> Self {
        self.format.trim = trim;
        self
    }

    pub fn set_lenient_eof(mut self, lenient: bool) -> Self {
        self.format.lenient_eof = lenient;
        self
    }

    pub fn set_trailing_data(mut self, trailing: bool) -> Self {
        self.format.trailing_data = trailing;
        self
    }

    pub fn set_max_rows(mut self, max: i64) -> Self {
        self.format.max_rows = max;
        self
    }
}
