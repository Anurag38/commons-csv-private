use std::io::{self, Read, Write};
use crate::enums::{QuoteMode, DuplicateHeaderMode};
use crate::error::CsvError;
use crate::constants;

/// Immutable CSV format specification.
#[derive(Clone, Debug)]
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
    pub(crate) max_rows: u64,
    pub(crate) null_string: Option<String>,
    pub(crate) quote_character: Option<char>,
    pub(crate) quoted_null_string: String,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) record_separator: Option<String>,
    pub(crate) skip_header_record: bool,
    pub(crate) trailing_data: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trim: bool,
}

impl CsvFormat {
    fn from_builder(b: &CsvFormatBuilder) -> Self {
        let quoted_null_string = {
            let q = b.quote_character.unwrap_or(constants::DOUBLE_QUOTE_CHAR);
            let ns = b.null_string.as_deref().unwrap_or("");
            format!("{}{}{}", q, ns, q)
        };
        CsvFormat {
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
            quoted_null_string,
            quote_mode: b.quote_mode,
            record_separator: b.record_separator.clone(),
            skip_header_record: b.skip_header_record,
            trailing_data: b.trailing_data,
            trailing_delimiter: b.trailing_delimiter,
            trim: b.trim,
        }
    }

    /// Return a builder initialized from this format.
    pub fn builder(&self) -> CsvFormatBuilder {
        CsvFormatBuilder {
            allow_missing_column_names: self.allow_missing_column_names,
            auto_flush: self.auto_flush,
            comment_marker: self.comment_marker,
            delimiter: self.delimiter.clone(),
            duplicate_header_mode: self.duplicate_header_mode,
            escape_character: self.escape_character,
            header_comments: self.header_comments.clone(),
            headers: self.headers.clone(),
            ignore_empty_lines: self.ignore_empty_lines,
            ignore_header_case: self.ignore_header_case,
            ignore_surrounding_spaces: self.ignore_surrounding_spaces,
            lenient_eof: self.lenient_eof,
            max_rows: self.max_rows,
            null_string: self.null_string.clone(),
            quote_character: self.quote_character,
            quote_mode: self.quote_mode,
            record_separator: self.record_separator.clone(),
            skip_header_record: self.skip_header_record,
            trailing_data: self.trailing_data,
            trailing_delimiter: self.trailing_delimiter,
            trim: self.trim,
        }
    }

    fn copy(&self) -> Self {
        self.clone()
    }

    // --- Predefined formats ---

    pub fn default_format() -> Self {
        CsvFormatBuilder::create().build().unwrap()
    }

    pub fn default_nospace() -> Self {
        Self::default_format().builder()
            .set_ignore_surrounding_spaces(false)
            .build().unwrap()
    }

    pub fn rfc4180() -> Self {
        Self::default_format().builder()
            .set_ignore_empty_lines(false)
            .build().unwrap()
    }

    pub fn excel() -> Self {
        Self::default_format().builder()
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .set_trailing_data(true)
            .set_lenient_eof(true)
            .build().unwrap()
    }

    pub fn tdf() -> Self {
        Self::default_format().builder()
            .set_delimiter_char(constants::TAB)
            .set_ignore_surrounding_spaces(true)
            .build().unwrap()
    }

    pub fn mysql() -> Self {
        Self::default_format().builder()
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote_char_opt(None)
            .set_record_separator_char(constants::LF)
            .set_null_string(constants::SQL_NULL_STRING)
            .set_quote_mode(QuoteMode::ALL_NON_NULL)
            .build().unwrap()
    }

    pub fn oracle() -> Self {
        // Oracle uses system line separator; for portability use "\n"
        let rs = "\n";
        Self::default_format().builder()
            .set_delimiter(",")
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_null_string(constants::SQL_NULL_STRING)
            .set_trim(true)
            .set_record_separator(rs)
            .set_quote_mode(QuoteMode::MINIMAL)
            .build().unwrap()
    }

    pub fn postgresql_csv() -> Self {
        Self::default_format().builder()
            .set_delimiter(",")
            .set_escape_char_opt(None)
            .set_ignore_empty_lines(false)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .set_null_string(constants::EMPTY)
            .set_quote_mode(QuoteMode::ALL_NON_NULL)
            .build().unwrap()
    }

    pub fn postgresql_text() -> Self {
        Self::default_format().builder()
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote_char_opt(None)
            .set_record_separator_char(constants::LF)
            .set_null_string(constants::SQL_NULL_STRING)
            .set_quote_mode(QuoteMode::ALL_NON_NULL)
            .build().unwrap()
    }

    pub fn informix_unload() -> Self {
        Self::default_format().builder()
            .set_delimiter_char(constants::PIPE)
            .set_escape_char(constants::BACKSLASH)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .build().unwrap()
    }

    pub fn informix_unload_csv() -> Self {
        Self::default_format().builder()
            .set_delimiter(",")
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .build().unwrap()
    }

    pub fn mongodb_csv() -> Self {
        Self::default_format().builder()
            .set_delimiter(",")
            .set_escape_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_mode(QuoteMode::MINIMAL)
            .build().unwrap()
    }

    pub fn mongodb_tsv() -> Self {
        Self::default_format().builder()
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_mode(QuoteMode::MINIMAL)
            .set_skip_header_record(false)
            .build().unwrap()
    }

    // --- Getters ---

    pub fn delimiter(&self) -> &str {
        &self.delimiter
    }

    pub fn delimiter_char(&self) -> char {
        self.delimiter.chars().next().unwrap_or(',')
    }

    pub fn quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn is_commenting_enabled(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    pub fn is_null_string_blank(&self) -> bool {
        match &self.null_string {
            None => false,
            Some(s) => s.trim().is_empty(),
        }
    }

    pub fn record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    pub fn headers(&self) -> Option<&[String]> {
        self.headers.as_deref()
    }

    pub fn header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    pub fn is_ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn is_ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn is_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn is_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn is_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn is_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn is_trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn is_trim(&self) -> bool {
        self.trim
    }

    pub fn is_auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn is_lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn max_rows(&self) -> u64 {
        self.max_rows
    }

    pub fn duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    pub fn quoted_null_string(&self) -> &str {
        &self.quoted_null_string
    }

    /// Parse a reader using this format, returning a CsvParser.
    pub fn parse<R: Read + 'static>(&self, reader: R) -> Result<crate::parser::CsvParser, crate::error::CsvError> {
        crate::parser::CsvParser::new(self.clone(), reader)
    }

    /// Print records using this format to a writer, returning a CsvPrinter.
    pub fn print<W: Write>(&self, writer: W) -> Result<crate::printer::CsvPrinter<W>, crate::error::CsvError> {
        crate::printer::CsvPrinter::new(self.clone(), writer)
    }
}

/// Builder for CsvFormat.
#[derive(Clone, Debug)]
pub struct CsvFormatBuilder {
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
    pub(crate) max_rows: u64,
    pub(crate) null_string: Option<String>,
    pub(crate) quote_character: Option<char>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) record_separator: Option<String>,
    pub(crate) skip_header_record: bool,
    pub(crate) trailing_data: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trim: bool,
}

impl CsvFormatBuilder {
    /// Create a default builder.
    pub fn create() -> Self {
        CsvFormatBuilder {
            allow_missing_column_names: false,
            auto_flush: false,
            comment_marker: None,
            delimiter: ",".to_string(),
            duplicate_header_mode: DuplicateHeaderMode::ALLOW_ALL,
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
            quote_mode: None,
            record_separator: Some(constants::CRLF.to_string()),
            skip_header_record: false,
            trailing_data: false,
            trailing_delimiter: false,
            trim: false,
        }
    }

    pub fn build(self) -> Result<CsvFormat, CsvError> {
        // Validate
        if self.delimiter.is_empty() {
            return Err(CsvError::new("The delimiter cannot be empty"));
        }
        if self.quote_character == Some('\r') || self.quote_character == Some('\n') {
            return Err(CsvError::new("The quoteCharacter cannot be a line break"));
        }
        if self.escape_character == Some('\r') || self.escape_character == Some('\n') {
            return Err(CsvError::new("The escape character cannot be a line break"));
        }
        if self.comment_marker == Some('\r') || self.comment_marker == Some('\n') {
            return Err(CsvError::new("The comment start marker character cannot be a line break"));
        }
        // char must not be contained in delimiter
        if let Some(q) = self.quote_character {
            if self.delimiter.contains(q) {
                return Err(CsvError::new(&format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')", q)));
            }
        }
        if let Some(e) = self.escape_character {
            if self.delimiter.contains(e) {
                return Err(CsvError::new(&format!(
                    "The escape character and the delimiter cannot be the same ('{}')", e)));
            }
        }
        if let Some(c) = self.comment_marker {
            if self.delimiter.contains(c) {
                return Err(CsvError::new(&format!(
                    "The comment start character and the delimiter cannot be the same ('{}')", c)));
            }
        }
        if self.quote_character.is_some() && self.quote_character == self.comment_marker {
            return Err(CsvError::new(&format!(
                "The comment start character and the quoteChar cannot be the same ('{}')",
                self.comment_marker.unwrap())));
        }
        if self.escape_character.is_some() && self.escape_character == self.comment_marker {
            return Err(CsvError::new(&format!(
                "The comment start and the escape character cannot be the same ('{}')",
                self.comment_marker.unwrap())));
        }
        // QuoteMode::NONE requires escape character
        if self.quote_mode == Some(QuoteMode::NONE) && self.escape_character.is_none() {
            return Err(CsvError::new("Quote mode set to NONE but no escape character is set"));
        }
        // Header duplicate checks
        if let Some(ref hdrs) = self.headers {
            if self.duplicate_header_mode != DuplicateHeaderMode::ALLOW_ALL {
                use std::collections::HashSet;
                let mut seen: HashSet<&str> = HashSet::new();
                let allow_empty_dups = self.duplicate_header_mode == DuplicateHeaderMode::ALLOW_EMPTY;
                for h in hdrs {
                    let key = if h.trim().is_empty() { "" } else { h.as_str() };
                    if !seen.insert(key) {
                        if !(key.is_empty() && allow_empty_dups) {
                            return Err(CsvError::new(&format!(
                                "The header contains a duplicate name: \"{}\"", h)));
                        }
                    }
                }
            }
        }
        Ok(CsvFormat::from_builder(&self))
    }

    /// Get the built format (alias for build, ignoring errors for convenience in predefined constructors).
    pub fn get(self) -> CsvFormat {
        CsvFormat::from_builder(&self)
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v; self
    }
    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.auto_flush = v; self
    }
    pub fn set_comment_marker(mut self, v: char) -> Self {
        self.comment_marker = Some(v); self
    }
    pub fn set_comment_marker_opt(mut self, v: Option<char>) -> Self {
        self.comment_marker = v; self
    }
    pub fn set_delimiter(mut self, v: &str) -> Self {
        self.delimiter = v.to_string(); self
    }
    pub fn set_delimiter_char(mut self, v: char) -> Self {
        self.delimiter = v.to_string(); self
    }
    pub fn set_duplicate_header_mode(mut self, v: DuplicateHeaderMode) -> Self {
        self.duplicate_header_mode = v; self
    }
    pub fn set_escape_char(mut self, v: char) -> Self {
        self.escape_character = Some(v); self
    }
    pub fn set_escape_char_opt(mut self, v: Option<char>) -> Self {
        self.escape_character = v; self
    }
    pub fn set_header(mut self, v: Vec<String>) -> Self {
        self.headers = Some(v); self
    }
    pub fn set_header_opt(mut self, v: Option<Vec<String>>) -> Self {
        self.headers = v; self
    }
    pub fn set_header_comments(mut self, v: Vec<String>) -> Self {
        self.header_comments = Some(v); self
    }
    pub fn set_ignore_empty_lines(mut self, v: bool) -> Self {
        self.ignore_empty_lines = v; self
    }
    pub fn set_ignore_header_case(mut self, v: bool) -> Self {
        self.ignore_header_case = v; self
    }
    pub fn set_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.ignore_surrounding_spaces = v; self
    }
    pub fn set_lenient_eof(mut self, v: bool) -> Self {
        self.lenient_eof = v; self
    }
    pub fn set_max_rows(mut self, v: u64) -> Self {
        self.max_rows = v; self
    }
    pub fn set_null_string(mut self, v: &str) -> Self {
        self.null_string = Some(v.to_string()); self
    }
    pub fn set_null_string_opt(mut self, v: Option<String>) -> Self {
        self.null_string = v; self
    }
    pub fn set_quote_char(mut self, v: char) -> Self {
        self.quote_character = Some(v); self
    }
    pub fn set_quote_char_opt(mut self, v: Option<char>) -> Self {
        self.quote_character = v; self
    }
    pub fn set_quote_mode(mut self, v: QuoteMode) -> Self {
        self.quote_mode = Some(v); self
    }
    pub fn set_quote_mode_opt(mut self, v: Option<QuoteMode>) -> Self {
        self.quote_mode = v; self
    }
    pub fn set_record_separator(mut self, v: &str) -> Self {
        self.record_separator = Some(v.to_string()); self
    }
    pub fn set_record_separator_char(mut self, v: char) -> Self {
        self.record_separator = Some(v.to_string()); self
    }
    pub fn set_record_separator_opt(mut self, v: Option<String>) -> Self {
        self.record_separator = v; self
    }
    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.skip_header_record = v; self
    }
    pub fn set_trailing_data(mut self, v: bool) -> Self {
        self.trailing_data = v; self
    }
    pub fn set_trailing_delimiter(mut self, v: bool) -> Self {
        self.trailing_delimiter = v; self
    }
    pub fn set_trim(mut self, v: bool) -> Self {
        self.trim = v; self
    }
}
