use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::{CsvError, CsvResult};
use crate::quote_mode::QuoteMode;

pub mod builder;
pub mod predefined;
pub mod print;

pub use builder::CsvFormatBuilder;
pub use predefined::*;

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
    /// None = Java null (bare builder); Some(mode) = explicitly set
    pub(crate) duplicate_header_mode: Option<DuplicateHeaderMode>,
    pub(crate) auto_flush: bool,
    pub(crate) max_rows: i64,
    /// Pre-computed quoted null string: `quote + null_string + quote`
    pub(crate) quoted_null_string: Option<String>,
}

impl CsvFormat {
    /// Create a builder pre-populated from this format (Builder.create(csvFormat))
    pub fn builder(&self) -> CsvFormatBuilder {
        CsvFormatBuilder::from_format(self)
    }

    /// Create a new format with the given single-char delimiter and ALL other fields null/false.
    /// Matches Java: `new CSVFormat(new Builder().setDelimiter(delimiter))`
    pub fn new_format(delimiter: char) -> Self {
        CsvFormatBuilder::new_bare()
            .set_delimiter_char(delimiter)
            .build()
            .expect("new_format always succeeds")
    }

    /// Returns true if the given character is a line break (CR or LF).
    pub fn is_line_break(c: char) -> bool {
        c == '\n' || c == '\r'
    }

    // --- getters ---

    pub fn delimiter(&self) -> char {
        self.delimiter.chars().next().unwrap_or(',')
    }

    pub fn delimiter_string(&self) -> &str {
        &self.delimiter
    }

    pub fn get_delimiter_string(&self) -> &str {
        &self.delimiter
    }

    pub fn get_delimiter_char_array(&self) -> Vec<char> {
        self.delimiter.chars().collect()
    }

    pub fn quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn get_quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    pub fn quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn get_quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn escape_character(&self) -> Option<char> {
        self.escape_character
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

    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn get_comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn get_record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn get_null_string(&self) -> Option<&str> {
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

    pub fn get_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn get_ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn get_ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn get_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn trim(&self) -> bool {
        self.trim
    }

    pub fn get_trim(&self) -> bool {
        self.trim
    }

    pub fn trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn get_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn get_trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn get_lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn get_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    /// Returns the duplicate header mode (Option: None means bare-builder/null).
    pub fn duplicate_header_mode(&self) -> Option<DuplicateHeaderMode> {
        self.duplicate_header_mode
    }

    pub fn get_allow_duplicate_header_names(&self) -> bool {
        self.duplicate_header_mode == Some(DuplicateHeaderMode::ALLOW_ALL)
    }

    pub fn auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn max_rows(&self) -> i64 {
        self.max_rows
    }

    pub fn get_max_rows(&self) -> i64 {
        self.max_rows
    }

    pub fn quoted_null_string(&self) -> Option<&str> {
        self.quoted_null_string.as_deref()
    }

    pub fn use_max_rows(&self) -> bool {
        self.max_rows > 0
    }

    pub fn use_row(&self, row_num: i64) -> bool {
        !self.use_max_rows() || row_num <= self.max_rows
    }

    /// Trim a string the Java way: strip chars <= U+0020 from both ends.
    pub fn trim_str(value: &str) -> &str {
        let bytes = value.as_bytes();
        let start = bytes.iter().position(|&b| b > b' ').unwrap_or(bytes.len());
        let end = bytes.iter().rposition(|&b| b > b' ').map(|i| i + 1).unwrap_or(0);
        if start >= end {
            ""
        } else {
            &value[start..end]
        }
    }

    /// Trim method that matches Java String.trim() semantics (strips <= U+0020).
    pub fn trim_value<'a>(&self, value: &'a str) -> &'a str {
        if self.trim {
            Self::trim_str(value)
        } else {
            value
        }
    }

    /// Validate the format, returning an error if any setting is inconsistent.
    /// Ported from CSVFormat.validate().
    pub fn validate(&self) -> CsvResult<()> {
        fn contains(s: &str, c: char) -> bool {
            s.contains(c)
        }
        if let Some(q) = self.quote_character {
            if contains(&self.delimiter, q) {
                return Err(CsvError::IllegalArgument(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    q
                )));
            }
        }
        if let Some(e) = self.escape_character {
            if contains(&self.delimiter, e) {
                return Err(CsvError::IllegalArgument(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    e
                )));
            }
        }
        if let Some(cm) = self.comment_marker {
            if contains(&self.delimiter, cm) {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if let (Some(q), Some(cm)) = (self.quote_character, self.comment_marker) {
            if q == cm {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if let (Some(e), Some(cm)) = (self.escape_character, self.comment_marker) {
            if e == cm {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::NONE) {
            return Err(CsvError::IllegalArgument(
                "Quote mode set to NONE but no escape character is set".to_string(),
            ));
        }
        // Delimiter cannot be empty
        if self.delimiter.is_empty() {
            return Err(CsvError::IllegalArgument(
                "The delimiter cannot be empty".to_string(),
            ));
        }
        // Delimiter cannot be a line break
        for c in self.delimiter.chars() {
            if Self::is_line_break(c) {
                return Err(CsvError::IllegalArgument(
                    "The delimiter cannot be a line break".to_string(),
                ));
            }
        }
        // Comment marker cannot be a line break
        if let Some(cm) = self.comment_marker {
            if Self::is_line_break(cm) {
                return Err(CsvError::IllegalArgument(
                    "The comment start marker character cannot be a line break".to_string(),
                ));
            }
        }
        // Escape character cannot be a line break
        if let Some(e) = self.escape_character {
            if Self::is_line_break(e) {
                return Err(CsvError::IllegalArgument(
                    "The escape character cannot be a line break".to_string(),
                ));
            }
        }
        // Quote character cannot be a line break
        if let Some(q) = self.quote_character {
            if Self::is_line_break(q) {
                return Err(CsvError::IllegalArgument(
                    "The quoteCharacter cannot be a line break".to_string(),
                ));
            }
        }
        // Validate headers
        if let Some(headers) = &self.header {
            let mode = self.duplicate_header_mode;
            if mode != Some(DuplicateHeaderMode::ALLOW_ALL) {
                let empty_dups_allowed = mode == Some(DuplicateHeaderMode::ALLOW_EMPTY);
                let mut seen = std::collections::HashSet::new();
                for h in headers {
                    let blank = h.trim().is_empty();
                    let key = if blank { "" } else { h.as_str() };
                    if !seen.insert(key.to_string()) {
                        if !(blank && empty_dups_allowed) {
                            return Err(CsvError::IllegalArgument(format!(
                                "The header contains a duplicate name: \"{}\" in {:?}. \
                                 If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                                h, headers
                            )));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
