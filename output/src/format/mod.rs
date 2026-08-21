use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::{CsvError, CsvResult};
use crate::quote_mode::QuoteMode;

/// Specifies the format of a CSV file for parsing and printing.
/// Ported from CSVFormat.java.
#[derive(Debug, Clone)]
pub struct CsvFormat {
    pub(crate) delimiter: String,
    pub(crate) quote_character: Option<char>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) escape_character: Option<char>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) record_separator: Option<String>,
    pub(crate) null_string: Option<String>,
    pub(crate) header: Option<Vec<String>>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) skip_header_record: bool,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) trim: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trailing_data: bool,
    pub(crate) lenient_eof: bool,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) duplicate_header_mode: DuplicateHeaderMode,
    pub(crate) auto_flush: bool,
    pub(crate) max_rows: i64,
    // Pre-computed quoted null string representation
    pub(crate) quoted_null_string: Option<String>,
}

impl CsvFormat {
    /// Create a new builder with default settings.
    pub fn builder() -> CsvFormatBuilder {
        CsvFormatBuilder::new()
    }

    /// Create a new format with the given single-char delimiter and all other settings at their defaults.
    pub fn new_format(delimiter: char) -> Self {
        CsvFormatBuilder::new()
            .set_delimiter_char(delimiter)
            .build()
            .expect("new_format always succeeds")
    }

    // --- getters ---

    pub fn delimiter(&self) -> char {
        self.delimiter.chars().next().unwrap_or(',')
    }

    pub fn delimiter_string(&self) -> &str {
        &self.delimiter
    }

    pub fn quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    pub fn quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    pub fn header(&self) -> Option<&[String]> {
        self.header.as_deref()
    }

    pub fn header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    pub fn skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn trim(&self) -> bool {
        self.trim
    }

    pub fn trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    pub fn get_allow_duplicate_header_names(&self) -> bool {
        self.duplicate_header_mode == DuplicateHeaderMode::ALLOW_ALL
    }

    pub fn auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn max_rows(&self) -> i64 {
        self.max_rows
    }

    pub fn quoted_null_string(&self) -> Option<&str> {
        self.quoted_null_string.as_deref()
    }

    /// Validate the format, returning an error if any setting is inconsistent.
    pub fn validate(&self) -> CsvResult<()> {
        unimplemented!("validate — implemented by t-format")
    }

    /// Returns true if the given character is a line break (CR or LF).
    pub fn is_line_break(c: char) -> bool {
        c == '\n' || c == '\r'
    }
}

/// Builder for `CsvFormat`.
#[derive(Debug, Clone)]
pub struct CsvFormatBuilder {
    inner: CsvFormat,
}

impl CsvFormatBuilder {
    pub fn new() -> Self {
        use crate::constants;
        CsvFormatBuilder {
            inner: CsvFormat {
                delimiter: constants::COMMA.to_string(),
                quote_character: Some(constants::DOUBLE_QUOTE_CHAR),
                quote_mode: None,
                escape_character: None,
                comment_marker: None,
                record_separator: Some(constants::CRLF.to_string()),
                null_string: None,
                header: None,
                header_comments: None,
                skip_header_record: false,
                ignore_empty_lines: true,
                ignore_surrounding_spaces: false,
                ignore_header_case: false,
                trim: false,
                trailing_delimiter: false,
                trailing_data: false,
                lenient_eof: false,
                allow_missing_column_names: false,
                duplicate_header_mode: DuplicateHeaderMode::ALLOW_ALL,
                auto_flush: false,
                max_rows: 0,
                quoted_null_string: None,
            },
        }
    }

    /// Create a builder pre-populated from an existing format.
    pub fn from_format(fmt: &CsvFormat) -> Self {
        CsvFormatBuilder { inner: fmt.clone() }
    }

    pub fn build(self) -> CsvResult<CsvFormat> {
        Ok(self.inner)
    }

    pub fn set_delimiter_char(mut self, delimiter: char) -> Self {
        self.inner.delimiter = delimiter.to_string();
        self
    }

    pub fn set_delimiter(mut self, delimiter: &str) -> Self {
        self.inner.delimiter = delimiter.to_string();
        self
    }

    pub fn set_quote(mut self, quote: Option<char>) -> Self {
        self.inner.quote_character = quote;
        self
    }

    pub fn set_quote_char(mut self, quote: char) -> Self {
        self.inner.quote_character = Some(quote);
        self
    }

    pub fn set_quote_mode(mut self, mode: Option<QuoteMode>) -> Self {
        self.inner.quote_mode = mode;
        self
    }

    pub fn set_escape(mut self, escape: Option<char>) -> Self {
        self.inner.escape_character = escape;
        self
    }

    pub fn set_escape_char(mut self, escape: char) -> Self {
        self.inner.escape_character = Some(escape);
        self
    }

    pub fn set_comment_marker(mut self, marker: Option<char>) -> Self {
        self.inner.comment_marker = marker;
        self
    }

    pub fn set_comment_marker_char(mut self, marker: char) -> Self {
        self.inner.comment_marker = Some(marker);
        self
    }

    pub fn set_record_separator(mut self, sep: Option<&str>) -> Self {
        self.inner.record_separator = sep.map(|s| s.to_string());
        self
    }

    pub fn set_record_separator_str(mut self, sep: &str) -> Self {
        self.inner.record_separator = Some(sep.to_string());
        self
    }

    pub fn set_record_separator_char(mut self, sep: char) -> Self {
        self.inner.record_separator = Some(sep.to_string());
        self
    }

    pub fn set_null_string(mut self, null_string: Option<&str>) -> Self {
        self.inner.null_string = null_string.map(|s| s.to_string());
        self
    }

    pub fn set_null_string_str(mut self, null_string: &str) -> Self {
        self.inner.null_string = Some(null_string.to_string());
        self
    }

    pub fn set_header(mut self, header: Option<Vec<String>>) -> Self {
        self.inner.header = header;
        self
    }

    pub fn set_header_vec(mut self, header: Vec<String>) -> Self {
        self.inner.header = Some(header);
        self
    }

    pub fn set_header_comments(mut self, comments: Option<Vec<String>>) -> Self {
        self.inner.header_comments = comments;
        self
    }

    pub fn set_skip_header_record(mut self, skip: bool) -> Self {
        self.inner.skip_header_record = skip;
        self
    }

    pub fn set_ignore_empty_lines(mut self, ignore: bool) -> Self {
        self.inner.ignore_empty_lines = ignore;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, ignore: bool) -> Self {
        self.inner.ignore_surrounding_spaces = ignore;
        self
    }

    pub fn set_ignore_header_case(mut self, ignore: bool) -> Self {
        self.inner.ignore_header_case = ignore;
        self
    }

    pub fn set_trim(mut self, trim: bool) -> Self {
        self.inner.trim = trim;
        self
    }

    pub fn set_trailing_delimiter(mut self, trailing: bool) -> Self {
        self.inner.trailing_delimiter = trailing;
        self
    }

    pub fn set_trailing_data(mut self, trailing: bool) -> Self {
        self.inner.trailing_data = trailing;
        self
    }

    pub fn set_lenient_eof(mut self, lenient: bool) -> Self {
        self.inner.lenient_eof = lenient;
        self
    }

    pub fn set_allow_missing_column_names(mut self, allow: bool) -> Self {
        self.inner.allow_missing_column_names = allow;
        self
    }

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        self.inner.duplicate_header_mode = mode;
        self
    }

    pub fn set_allow_duplicate_header_names(mut self, allow: bool) -> Self {
        self.inner.duplicate_header_mode = if allow {
            DuplicateHeaderMode::ALLOW_ALL
        } else {
            DuplicateHeaderMode::ALLOW_EMPTY
        };
        self
    }

    pub fn set_auto_flush(mut self, auto_flush: bool) -> Self {
        self.inner.auto_flush = auto_flush;
        self
    }

    pub fn set_max_rows(mut self, max_rows: i64) -> Self {
        self.inner.max_rows = max_rows;
        self
    }
}

impl Default for CsvFormatBuilder {
    fn default() -> Self {
        CsvFormatBuilder::new()
    }
}
