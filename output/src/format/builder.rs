use crate::constants;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvResult;
use crate::format::CsvFormat;
use crate::quote_mode::QuoteMode;

/// Builder for `CsvFormat`.
///
/// Two construction modes match Java:
/// - `new_bare()`: ALL fields null/false — used by `new_format()` and csv-conform requests without preset.
/// - `new_default()` / `create()`: DEFAULT-populated — delimiter=',', quote='"', rec_sep="\r\n",
///   ignore_empty_lines=true, duplicate_header_mode=ALLOW_ALL.
#[derive(Debug, Clone)]
pub struct CsvFormatBuilder {
    delimiter: Option<String>,
    quote_character: Option<char>,
    quote_character_set: bool,  // track whether quote was explicitly set to None
    quote_mode: Option<QuoteMode>,
    escape_character: Option<char>,
    comment_marker: Option<char>,
    record_separator: Option<String>,
    null_string: Option<String>,
    header: Option<Vec<String>>,
    header_comments: Option<Vec<String>>,
    skip_header_record: bool,
    ignore_empty_lines: bool,
    ignore_surrounding_spaces: bool,
    ignore_header_case: bool,
    trim: bool,
    trailing_delimiter: bool,
    trailing_data: bool,
    lenient_eof: bool,
    allow_missing_column_names: bool,
    duplicate_header_mode: Option<DuplicateHeaderMode>,
    auto_flush: bool,
    max_rows: i64,
    // Tracks whether quote was explicitly cleared to None
    quote_cleared: bool,
}

impl CsvFormatBuilder {
    /// Bare builder: all fields null/false (Java `new Builder()`).
    /// Used by `new_format()` and csv-conform without preset.
    pub fn new_bare() -> Self {
        CsvFormatBuilder {
            delimiter: None,
            quote_character: None,
            quote_character_set: false,
            quote_cleared: false,
            quote_mode: None,
            escape_character: None,
            comment_marker: None,
            record_separator: None,
            null_string: None,
            header: None,
            header_comments: None,
            skip_header_record: false,
            ignore_empty_lines: false,
            ignore_surrounding_spaces: false,
            ignore_header_case: false,
            trim: false,
            trailing_delimiter: false,
            trailing_data: false,
            lenient_eof: false,
            allow_missing_column_names: false,
            duplicate_header_mode: None,
            auto_flush: false,
            max_rows: 0,
        }
    }

    /// Default builder: matches Java `Builder.create()`.
    /// delimiter=',', quote='"', record_separator="\r\n", ignore_empty_lines=true, dup_mode=ALLOW_ALL.
    pub fn new_default() -> Self {
        let mut b = Self::new_bare();
        b.delimiter = Some(constants::COMMA.to_string());
        b.quote_character = Some(constants::DOUBLE_QUOTE_CHAR);
        b.quote_character_set = true;
        b.record_separator = Some(constants::CRLF.to_string());
        b.ignore_empty_lines = true;
        b.duplicate_header_mode = Some(DuplicateHeaderMode::ALLOW_ALL);
        b
    }

    /// Alias kept for compatibility: same as `new_default()`.
    pub fn new() -> Self {
        Self::new_default()
    }

    /// Create a builder pre-populated from an existing format (Java `Builder.create(csvFormat)`).
    pub fn from_format(fmt: &CsvFormat) -> Self {
        CsvFormatBuilder {
            delimiter: Some(fmt.delimiter.clone()),
            quote_character: fmt.quote_character,
            quote_character_set: true,
            quote_cleared: fmt.quote_character.is_none(),
            quote_mode: fmt.quote_mode,
            escape_character: fmt.escape_character,
            comment_marker: fmt.comment_marker,
            record_separator: fmt.record_separator.clone(),
            null_string: fmt.null_string.clone(),
            header: fmt.header.clone(),
            header_comments: fmt.header_comments.clone(),
            skip_header_record: fmt.skip_header_record,
            ignore_empty_lines: fmt.ignore_empty_lines,
            ignore_surrounding_spaces: fmt.ignore_surrounding_spaces,
            ignore_header_case: fmt.ignore_header_case,
            trim: fmt.trim,
            trailing_delimiter: fmt.trailing_delimiter,
            trailing_data: fmt.trailing_data,
            lenient_eof: fmt.lenient_eof,
            allow_missing_column_names: fmt.allow_missing_column_names,
            duplicate_header_mode: fmt.duplicate_header_mode,
            auto_flush: fmt.auto_flush,
            max_rows: fmt.max_rows,
        }
    }

    /// Build the format, validating and returning error if invalid.
    pub fn build(self) -> CsvResult<CsvFormat> {
        // Compute quoted_null_string
        let quoted_null_string = if let Some(ref ns) = self.null_string {
            let q = self.quote_character.unwrap_or(constants::DOUBLE_QUOTE_CHAR);
            Some(format!("{}{}{}", q, ns, q))
        } else {
            None
        };
        let delimiter = self.delimiter.unwrap_or_else(|| ",".to_string());
        let fmt = CsvFormat {
            delimiter,
            quote_character: self.quote_character,
            quote_mode: self.quote_mode,
            escape_character: self.escape_character,
            comment_marker: self.comment_marker,
            record_separator: self.record_separator,
            null_string: self.null_string,
            header: self.header,
            header_comments: self.header_comments,
            skip_header_record: self.skip_header_record,
            ignore_empty_lines: self.ignore_empty_lines,
            ignore_surrounding_spaces: self.ignore_surrounding_spaces,
            ignore_header_case: self.ignore_header_case,
            trim: self.trim,
            trailing_delimiter: self.trailing_delimiter,
            trailing_data: self.trailing_data,
            lenient_eof: self.lenient_eof,
            allow_missing_column_names: self.allow_missing_column_names,
            duplicate_header_mode: self.duplicate_header_mode,
            auto_flush: self.auto_flush,
            max_rows: self.max_rows,
            quoted_null_string,
        };
        fmt.validate()?;
        Ok(fmt)
    }

    // --- setters ---

    pub fn set_delimiter_char(mut self, delimiter: char) -> Self {
        self.delimiter = Some(delimiter.to_string());
        self
    }

    pub fn set_delimiter(mut self, delimiter: &str) -> Self {
        self.delimiter = Some(delimiter.to_string());
        self
    }

    pub fn set_quote(mut self, quote: Option<char>) -> Self {
        self.quote_character = quote;
        self.quote_character_set = true;
        self.quote_cleared = quote.is_none();
        self
    }

    pub fn set_quote_char(mut self, quote: char) -> Self {
        self.quote_character = Some(quote);
        self.quote_character_set = true;
        self.quote_cleared = false;
        self
    }

    pub fn set_quote_mode(mut self, mode: Option<QuoteMode>) -> Self {
        self.quote_mode = mode;
        self
    }

    pub fn set_quote_mode_val(mut self, mode: QuoteMode) -> Self {
        self.quote_mode = Some(mode);
        self
    }

    pub fn set_escape(mut self, escape: Option<char>) -> Self {
        self.escape_character = escape;
        self
    }

    pub fn set_escape_char(mut self, escape: char) -> Self {
        self.escape_character = Some(escape);
        self
    }

    pub fn set_comment_marker(mut self, marker: Option<char>) -> Self {
        self.comment_marker = marker;
        self
    }

    pub fn set_comment_marker_char(mut self, marker: char) -> Self {
        self.comment_marker = Some(marker);
        self
    }

    pub fn set_record_separator(mut self, sep: Option<&str>) -> Self {
        self.record_separator = sep.map(|s| s.to_string());
        self
    }

    pub fn set_record_separator_str(mut self, sep: &str) -> Self {
        self.record_separator = Some(sep.to_string());
        self
    }

    pub fn set_record_separator_char(mut self, sep: char) -> Self {
        self.record_separator = Some(sep.to_string());
        self
    }

    pub fn set_null_string(mut self, null_string: Option<&str>) -> Self {
        self.null_string = null_string.map(|s| s.to_string());
        self
    }

    pub fn set_null_string_str(mut self, null_string: &str) -> Self {
        self.null_string = Some(null_string.to_string());
        self
    }

    pub fn set_header(mut self, header: Option<Vec<String>>) -> Self {
        self.header = header;
        self
    }

    pub fn set_header_vec(mut self, header: Vec<String>) -> Self {
        self.header = Some(header);
        self
    }

    pub fn set_header_comments(mut self, comments: Option<Vec<String>>) -> Self {
        self.header_comments = comments;
        self
    }

    pub fn set_skip_header_record(mut self, skip: bool) -> Self {
        self.skip_header_record = skip;
        self
    }

    pub fn set_ignore_empty_lines(mut self, ignore: bool) -> Self {
        self.ignore_empty_lines = ignore;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, ignore: bool) -> Self {
        self.ignore_surrounding_spaces = ignore;
        self
    }

    pub fn set_ignore_header_case(mut self, ignore: bool) -> Self {
        self.ignore_header_case = ignore;
        self
    }

    pub fn set_trim(mut self, trim: bool) -> Self {
        self.trim = trim;
        self
    }

    pub fn set_trailing_delimiter(mut self, trailing: bool) -> Self {
        self.trailing_delimiter = trailing;
        self
    }

    pub fn set_trailing_data(mut self, trailing: bool) -> Self {
        self.trailing_data = trailing;
        self
    }

    pub fn set_lenient_eof(mut self, lenient: bool) -> Self {
        self.lenient_eof = lenient;
        self
    }

    pub fn set_allow_missing_column_names(mut self, allow: bool) -> Self {
        self.allow_missing_column_names = allow;
        self
    }

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        self.duplicate_header_mode = Some(mode);
        self
    }

    pub fn set_allow_duplicate_header_names(mut self, allow: bool) -> Self {
        self.duplicate_header_mode = Some(if allow {
            DuplicateHeaderMode::ALLOW_ALL
        } else {
            DuplicateHeaderMode::ALLOW_EMPTY
        });
        self
    }

    pub fn set_auto_flush(mut self, auto_flush: bool) -> Self {
        self.auto_flush = auto_flush;
        self
    }

    pub fn set_max_rows(mut self, max_rows: i64) -> Self {
        self.max_rows = max_rows;
        self
    }
}

impl Default for CsvFormatBuilder {
    fn default() -> Self {
        CsvFormatBuilder::new_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duplicate_header_mode::DuplicateHeaderMode;

    #[test]
    fn test_bare_builder_defaults() {
        let b = CsvFormatBuilder::new_bare();
        // Build with a delimiter so it succeeds
        let fmt = b.set_delimiter_char(',').build().unwrap();
        assert_eq!(fmt.delimiter(), ',');
        assert!(fmt.quote_character().is_none());
        assert!(fmt.record_separator().is_none());
        assert!(!fmt.ignore_empty_lines());
        assert!(fmt.duplicate_header_mode().is_none());
        assert!(fmt.escape_character().is_none());
        assert!(fmt.null_string().is_none());
        assert!(!fmt.skip_header_record());
        assert!(!fmt.trim());
        assert!(!fmt.trailing_delimiter());
        assert!(!fmt.trailing_data());
        assert!(!fmt.lenient_eof());
        assert!(!fmt.allow_missing_column_names());
    }

    #[test]
    fn test_default_builder_defaults() {
        let fmt = CsvFormatBuilder::new_default().build().unwrap();
        assert_eq!(fmt.delimiter(), ',');
        assert_eq!(fmt.quote_character(), Some('"'));
        assert_eq!(fmt.record_separator(), Some("\r\n"));
        assert!(fmt.ignore_empty_lines());
        assert_eq!(fmt.duplicate_header_mode(), Some(DuplicateHeaderMode::ALLOW_ALL));
    }

    #[test]
    fn test_new_format_bare() {
        let fmt = CsvFormat::new_format('\t');
        assert_eq!(fmt.delimiter(), '\t');
        assert!(fmt.quote_character().is_none());
        assert!(fmt.record_separator().is_none());
        assert!(!fmt.ignore_empty_lines());
        assert!(fmt.duplicate_header_mode().is_none());
    }

    #[test]
    fn test_validate_quote_equals_delimiter() {
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_quote_char(',')
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_escape_equals_delimiter() {
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_escape_char(',')
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_comment_equals_delimiter() {
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_comment_marker_char(',')
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_quote_equals_comment() {
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_quote_char('#')
            .set_comment_marker_char('#')
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_escape_equals_comment() {
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_escape_char('#')
            .set_comment_marker_char('#')
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_quote_mode_none_no_escape() {
        use crate::quote_mode::QuoteMode;
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_quote_mode_val(QuoteMode::NONE)
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_quote_mode_none_with_escape_ok() {
        use crate::quote_mode::QuoteMode;
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_quote_mode_val(QuoteMode::NONE)
            .set_escape_char('\\')
            .build();
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_delimiter_empty() {
        // Empty delimiter should fail
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter("")
            .build();
        assert!(result.is_err());
        let msg = format!("{:?}", result.unwrap_err());
        assert!(msg.contains("delimiter cannot be empty"), "msg={}", msg);
    }

    #[test]
    fn test_validate_delimiter_cr() {
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char('\r')
            .build();
        assert!(result.is_err());
        let msg = format!("{:?}", result.unwrap_err());
        assert!(msg.contains("delimiter cannot be a line break"), "msg={}", msg);
    }

    #[test]
    fn test_validate_delimiter_lf() {
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char('\n')
            .build();
        assert!(result.is_err());
        let msg = format!("{:?}", result.unwrap_err());
        assert!(msg.contains("delimiter cannot be a line break"), "msg={}", msg);
    }

    #[test]
    fn test_validate_comment_marker_cr() {
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_comment_marker_char('\r')
            .build();
        assert!(result.is_err());
        let msg = format!("{:?}", result.unwrap_err());
        assert!(msg.contains("comment start marker character cannot be a line break"), "msg={}", msg);
    }

    #[test]
    fn test_validate_escape_cr() {
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_escape_char('\r')
            .build();
        assert!(result.is_err());
        let msg = format!("{:?}", result.unwrap_err());
        assert!(msg.contains("escape character cannot be a line break"), "msg={}", msg);
    }

    #[test]
    fn test_validate_quote_lf() {
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_quote_char('\n')
            .build();
        assert!(result.is_err());
        let msg = format!("{:?}", result.unwrap_err());
        assert!(msg.contains("quoteCharacter cannot be a line break"), "msg={}", msg);
    }

    #[test]
    fn test_validate_bare_builder_duplicate_header_fails() {
        // bare builder has duplicate_header_mode = None; Java treats null as DISALLOW,
        // so duplicate headers must be rejected.
        let result = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_header_vec(vec!["a".to_string(), "a".to_string()])
            .build();
        assert!(result.is_err(), "bare builder with duplicate headers should fail validate()");
        let msg = format!("{:?}", result.unwrap_err());
        assert!(msg.contains("duplicate"), "error should mention duplicate, got: {}", msg);
    }
}
