use crate::error::CsvError;
use crate::quote_mode::QuoteMode;
use crate::duplicate_header_mode::DuplicateHeaderMode;

/// CSV format specification, mirroring Java's `CSVFormat`.
///
/// This struct is the central configuration object for both reading and writing
/// CSV data. It is constructed via [`CsvFormat::builder`].
#[derive(Debug, Clone)]
pub struct CsvFormat {
    pub(crate) delimiter: String,
    pub(crate) quote: Option<char>,
    pub(crate) escape: Option<char>,
    pub(crate) record_separator: String,
    pub(crate) null_string: Option<String>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) trim: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) skip_header_record: bool,
    pub(crate) header: Option<Vec<String>>,
    pub(crate) duplicate_header_mode: DuplicateHeaderMode,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) auto_flush: bool,
}

impl CsvFormat {
    /// Returns a builder for constructing a `CsvFormat`.
    pub fn builder() -> CsvFormatBuilder {
        todo!()
    }

    /// Returns the delimiter string.
    pub fn delimiter(&self) -> &str {
        todo!()
    }
}

/// Builder for [`CsvFormat`].
#[derive(Debug, Clone)]
pub struct CsvFormatBuilder {
    inner: CsvFormat,
}

impl CsvFormatBuilder {
    pub fn set_delimiter(mut self, delimiter: impl Into<String>) -> Self {
        todo!()
    }

    pub fn set_quote(mut self, quote: Option<char>) -> Self {
        todo!()
    }

    pub fn set_escape(mut self, escape: Option<char>) -> Self {
        todo!()
    }

    pub fn set_record_separator(mut self, sep: impl Into<String>) -> Self {
        todo!()
    }

    pub fn set_null_string(mut self, s: Option<impl Into<String>>) -> Self {
        todo!()
    }

    pub fn set_quote_mode(mut self, mode: Option<QuoteMode>) -> Self {
        todo!()
    }

    pub fn set_comment_marker(mut self, c: Option<char>) -> Self {
        todo!()
    }

    pub fn set_ignore_empty_lines(mut self, v: bool) -> Self {
        todo!()
    }

    pub fn set_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        todo!()
    }

    pub fn set_trim(mut self, v: bool) -> Self {
        todo!()
    }

    pub fn set_trailing_delimiter(mut self, v: bool) -> Self {
        todo!()
    }

    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        todo!()
    }

    pub fn set_header(mut self, header: Option<Vec<String>>) -> Self {
        todo!()
    }

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        todo!()
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        todo!()
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        todo!()
    }

    pub fn build(self) -> Result<CsvFormat, CsvError> {
        todo!()
    }
}
