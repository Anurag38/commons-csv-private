use std::io::{Read, Write};
use crate::constants::*;
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;

/// Specifies the format of a CSV file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CSVFormat {
    pub(crate) delimiter: char,
    pub(crate) quote_char: Option<char>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) escape_char: Option<char>,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) record_separator: Option<String>,
    pub(crate) null_string: Option<String>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) header: Option<Vec<String>>,
    pub(crate) skip_header_record: bool,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) trim: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) auto_flush: bool,
    pub(crate) mutable_records: bool,
}

impl CSVFormat {
    // ---- predefined formats ----

    /// Standard comma separated format.
    pub fn default_format() -> Self {
        CSVFormat {
            delimiter: COMMA,
            quote_char: Some(DOUBLE_QUOTE_CHAR),
            quote_mode: None,
            comment_marker: None,
            escape_char: None,
            ignore_surrounding_spaces: false,
            ignore_empty_lines: true,
            record_separator: Some(CRLF.to_string()),
            null_string: None,
            header_comments: None,
            header: None,
            skip_header_record: false,
            allow_missing_column_names: false,
            ignore_header_case: false,
            trim: false,
            trailing_delimiter: false,
            auto_flush: false,
            mutable_records: false,
        }
    }

    pub fn excel() -> Self {
        Self::default_format()
            .with_ignore_empty_lines(false)
            .with_allow_missing_column_names(true)
    }

    pub fn rfc4180() -> Self {
        Self::default_format().with_ignore_empty_lines(false)
    }

    pub fn mysql() -> Self {
        Self::default_format()
            .with_delimiter('\t')
            .with_escape(BACKSLASH)
            .with_ignore_empty_lines(false)
            .with_quote_opt(None)
            .with_record_separator_str("\n")
            .with_null_string("\\N")
    }

    pub fn tdf() -> Self {
        Self::default_format()
            .with_delimiter(TAB)
            .with_ignore_surrounding_spaces(true)
    }

    pub fn postgresql_csv() -> Self {
        Self::default_format()
            .with_delimiter(COMMA)
            .with_escape_opt(None)
            .with_ignore_empty_lines(false)
            .with_null_string("")
    }

    pub fn postgresql_text() -> Self {
        Self::default_format()
            .with_delimiter('\t')
            .with_escape(BACKSLASH)
            .with_ignore_empty_lines(false)
            .with_null_string("\\N")
            .with_quote_opt(None)
    }

    pub fn informix_unload() -> Self {
        Self::default_format()
            .with_delimiter(PIPE)
            .with_escape(BACKSLASH)
            .with_quote(DOUBLE_QUOTE_CHAR)
            .with_record_separator_char(LF)
    }

    pub fn informix_unload_csv() -> Self {
        Self::default_format()
            .with_delimiter(COMMA)
            .with_quote(DOUBLE_QUOTE_CHAR)
            .with_record_separator_char(LF)
    }

    // ---- static constructors ----

    pub fn new_format(delimiter: char) -> Self {
        CSVFormat {
            delimiter,
            quote_char: None,
            quote_mode: None,
            comment_marker: None,
            escape_char: None,
            ignore_surrounding_spaces: false,
            ignore_empty_lines: false,
            record_separator: None,
            null_string: None,
            header_comments: None,
            header: None,
            skip_header_record: false,
            allow_missing_column_names: false,
            ignore_header_case: false,
            trim: false,
            trailing_delimiter: false,
            auto_flush: false,
            mutable_records: false,
        }
    }

    /// Get a predefined format by name.
    pub fn value_of(format: &str) -> Option<Self> {
        match format {
            "DEFAULT" => Some(Self::default_format()),
            "EXCEL" => Some(Self::excel()),
            "RFC4180" => Some(Self::rfc4180()),
            "MYSQL" => Some(Self::mysql()),
            "TDF" => Some(Self::tdf()),
            "POSTGRESQL_CSV" => Some(Self::postgresql_csv()),
            "POSTGRESQL_TEXT" => Some(Self::postgresql_text()),
            "INFORMIX_UNLOAD" => Some(Self::informix_unload()),
            "INFORMIX_UNLOAD_CSV" => Some(Self::informix_unload_csv()),
            _ => None,
        }
    }

    // ---- getters ----

    pub fn delimiter(&self) -> char { self.delimiter }
    pub fn get_delimiter(&self) -> char { self.delimiter }
    pub fn quote_character(&self) -> Option<char> { self.quote_char }
    pub fn get_quote_character(&self) -> Option<char> { self.quote_char }
    pub fn quote_mode(&self) -> Option<QuoteMode> { self.quote_mode }
    pub fn get_quote_mode(&self) -> Option<QuoteMode> { self.quote_mode }
    pub fn comment_marker(&self) -> Option<char> { self.comment_marker }
    pub fn get_comment_marker(&self) -> Option<char> { self.comment_marker }
    pub fn escape_character(&self) -> Option<char> { self.escape_char }
    pub fn get_escape_character(&self) -> Option<char> { self.escape_char }
    pub fn ignore_surrounding_spaces(&self) -> bool { self.ignore_surrounding_spaces }
    pub fn get_ignore_surrounding_spaces(&self) -> bool { self.ignore_surrounding_spaces }
    pub fn ignore_empty_lines(&self) -> bool { self.ignore_empty_lines }
    pub fn get_ignore_empty_lines(&self) -> bool { self.ignore_empty_lines }
    pub fn record_separator(&self) -> Option<&str> { self.record_separator.as_deref() }
    pub fn get_record_separator(&self) -> Option<&str> { self.record_separator.as_deref() }
    pub fn null_string(&self) -> Option<&str> { self.null_string.as_deref() }
    pub fn get_null_string(&self) -> Option<&str> { self.null_string.as_deref() }
    pub fn header(&self) -> Option<&[String]> { self.header.as_deref() }
    pub fn get_header(&self) -> Option<&[String]> { self.header.as_deref() }
    pub fn header_comments(&self) -> Option<&[String]> { self.header_comments.as_deref() }
    pub fn get_header_comments(&self) -> Option<&[String]> { self.header_comments.as_deref() }
    pub fn skip_header_record(&self) -> bool { self.skip_header_record }
    pub fn get_skip_header_record(&self) -> bool { self.skip_header_record }
    pub fn allow_missing_column_names(&self) -> bool { self.allow_missing_column_names }
    pub fn get_allow_missing_column_names(&self) -> bool { self.allow_missing_column_names }
    pub fn ignore_header_case(&self) -> bool { self.ignore_header_case }
    pub fn get_ignore_header_case(&self) -> bool { self.ignore_header_case }
    pub fn trim(&self) -> bool { self.trim }
    pub fn get_trim(&self) -> bool { self.trim }
    pub fn trailing_delimiter(&self) -> bool { self.trailing_delimiter }
    pub fn get_trailing_delimiter(&self) -> bool { self.trailing_delimiter }
    pub fn auto_flush(&self) -> bool { self.auto_flush }
    pub fn get_auto_flush(&self) -> bool { self.auto_flush }
    pub fn is_mutable_records(&self) -> bool { self.mutable_records }

    // ---- predicates ----

    pub fn is_quote_character_set(&self) -> bool { self.quote_char.is_some() }
    pub fn is_escape_character_set(&self) -> bool { self.escape_char.is_some() }
    pub fn is_comment_marker_set(&self) -> bool { self.comment_marker.is_some() }
    pub fn is_null_string_set(&self) -> bool { self.null_string.is_some() }

    // ---- builders ----

    pub fn with_delimiter(mut self, delimiter: char) -> Self {
        self.delimiter = delimiter; self
    }

    pub fn with_quote(mut self, quote: char) -> Self {
        self.quote_char = Some(quote); self
    }

    pub fn with_quote_opt(mut self, quote: Option<char>) -> Self {
        self.quote_char = quote; self
    }

    pub fn with_quote_mode(mut self, mode: QuoteMode) -> Self {
        self.quote_mode = Some(mode); self
    }

    pub fn with_quote_mode_opt(mut self, mode: Option<QuoteMode>) -> Self {
        self.quote_mode = mode; self
    }

    pub fn with_comment_marker(mut self, marker: char) -> Self {
        self.comment_marker = Some(marker); self
    }

    pub fn with_comment_marker_opt(mut self, marker: Option<char>) -> Self {
        self.comment_marker = marker; self
    }

    pub fn with_escape(mut self, escape: char) -> Self {
        self.escape_char = Some(escape); self
    }

    pub fn with_escape_opt(mut self, escape: Option<char>) -> Self {
        self.escape_char = escape; self
    }

    pub fn with_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.ignore_surrounding_spaces = v; self
    }

    pub fn with_ignore_empty_lines(mut self, v: bool) -> Self {
        self.ignore_empty_lines = v; self
    }

    pub fn with_record_separator_str(mut self, sep: &str) -> Self {
        self.record_separator = Some(sep.to_string()); self
    }

    pub fn with_record_separator_char(mut self, sep: char) -> Self {
        self.record_separator = Some(sep.to_string()); self
    }

    pub fn with_record_separator_opt(mut self, sep: Option<String>) -> Self {
        self.record_separator = sep; self
    }

    pub fn with_null_string(mut self, s: &str) -> Self {
        self.null_string = Some(s.to_string()); self
    }

    pub fn with_null_string_opt(mut self, s: Option<String>) -> Self {
        self.null_string = s; self
    }

    pub fn with_header(mut self, header: Vec<String>) -> Self {
        self.header = Some(header); self
    }

    pub fn with_header_opt(mut self, header: Option<Vec<String>>) -> Self {
        self.header = header; self
    }

    pub fn with_header_comments(mut self, comments: Vec<String>) -> Self {
        self.header_comments = Some(comments); self
    }

    pub fn with_header_comments_opt(mut self, comments: Option<Vec<String>>) -> Self {
        self.header_comments = comments; self
    }

    pub fn with_skip_header_record(mut self, v: bool) -> Self {
        self.skip_header_record = v; self
    }

    pub fn with_allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v; self
    }

    pub fn with_ignore_header_case(mut self, v: bool) -> Self {
        self.ignore_header_case = v; self
    }

    pub fn with_trim(mut self, v: bool) -> Self {
        self.trim = v; self
    }

    pub fn with_trailing_delimiter(mut self, v: bool) -> Self {
        self.trailing_delimiter = v; self
    }

    pub fn with_auto_flush(mut self, v: bool) -> Self {
        self.auto_flush = v; self
    }

    pub fn with_mutable_records(mut self, v: bool) -> Self {
        self.mutable_records = v; self
    }

    pub fn with_first_record_as_header(self) -> Self {
        self.with_header_opt(Some(vec![]))
            .with_skip_header_record(true)
    }

    pub fn with_system_record_separator(self) -> Self {
        let sep = if cfg!(windows) { "\r\n" } else { "\n" };
        self.with_record_separator_str(sep)
    }

    // ---- format / print helpers ----

    /// Format values into a string using this format.
    pub fn format(&self, values: &[Option<&str>]) -> Result<String, CsvError> {
        unimplemented!()
    }

    /// Print a value to an appendable output.
    pub fn print_and_quote<W: Write>(&self, value: &str, out: &mut W, new_record: bool) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Print and escape a value.
    pub fn print_and_escape<W: Write>(&self, value: &str, out: &mut W) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Print a newline record separator.
    pub fn println<W: Write>(&self, out: &mut W) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Print a single record.
    pub fn print_record<W: Write>(&self, out: &mut W, values: &[Option<&str>]) -> Result<(), CsvError> {
        unimplemented!()
    }

    /// Validate the format configuration.
    pub fn validate(&self) -> Result<(), CsvError> {
        unimplemented!()
    }
}
