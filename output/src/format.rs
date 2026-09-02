// Port of CSVFormat.java

use crate::quote_mode::QuoteMode;
use crate::{CsvError, Result};

/// Specifies the format of a CSV file and parses/prints CSV data.
#[derive(Debug, Clone)]
pub struct CSVFormat {
    pub(crate) delimiter: char,
    pub(crate) quote_character: Option<char>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) escape_character: Option<char>,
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

fn is_line_break(c: char) -> bool {
    c == '\n' || c == '\r'
}

impl CSVFormat {
    // ---- Internal constructor ----

    fn new_internal(delimiter: char) -> Self {
        CSVFormat {
            delimiter,
            quote_character: None,
            quote_mode: None,
            comment_marker: None,
            escape_character: None,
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

    // ---- Predefined formats ----

    /// DEFAULT: comma delimiter, double-quote, ignoreEmptyLines=true, recordSeparator=\r\n
    pub fn default_format() -> Self {
        CSVFormat {
            delimiter: ',',
            quote_character: Some('"'),
            quote_mode: None,
            comment_marker: None,
            escape_character: None,
            ignore_surrounding_spaces: false,
            ignore_empty_lines: true,
            record_separator: Some("\r\n".to_string()),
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
            .with_allow_missing_column_names_value(true)
    }

    pub fn informix_unload() -> Self {
        Self::default_format()
            .with_delimiter('|')
            .with_escape(Some('\\'))
            .with_quote(Some('"'))
            .with_record_separator(Some("\n".to_string()))
    }

    pub fn informix_unload_csv() -> Self {
        Self::default_format()
            .with_delimiter(',')
            .with_quote(Some('"'))
            .with_record_separator(Some("\n".to_string()))
    }

    pub fn mysql() -> Self {
        Self::default_format()
            .with_delimiter('\t')
            .with_escape(Some('\\'))
            .with_ignore_empty_lines(false)
            .with_quote(None)
            .with_record_separator(Some("\n".to_string()))
            .with_null_string(Some("\\N".to_string()))
            .with_quote_mode(Some(QuoteMode::AllNonNull))
    }

    pub fn postgresql_csv() -> Self {
        Self::default_format()
            .with_delimiter(',')
            .with_escape(Some('"'))
            .with_ignore_empty_lines(false)
            .with_quote(Some('"'))
            .with_record_separator(Some("\n".to_string()))
            .with_null_string(Some("".to_string()))
            .with_quote_mode(Some(QuoteMode::AllNonNull))
    }

    pub fn postgresql_text() -> Self {
        Self::default_format()
            .with_delimiter('\t')
            .with_escape(Some('"'))
            .with_ignore_empty_lines(false)
            .with_quote(Some('"'))
            .with_record_separator(Some("\n".to_string()))
            .with_null_string(Some("\\N".to_string()))
            .with_quote_mode(Some(QuoteMode::AllNonNull))
    }

    pub fn rfc4180() -> Self {
        Self::default_format().with_ignore_empty_lines(false)
    }

    pub fn tdf() -> Self {
        Self::default_format()
            .with_delimiter('\t')
            .with_ignore_surrounding_spaces(true)
    }

    /// Creates a new CSV format with the specified delimiter. All other fields default to null/false.
    pub fn new_format(delimiter: char) -> Result<Self> {
        let fmt = Self::new_internal(delimiter);
        fmt.validate()?;
        Ok(fmt)
    }

    /// Gets a predefined format by name (matches Java Predefined enum names).
    pub fn value_of(name: &str) -> Result<Self> {
        match name {
            "DEFAULT" | "Default" => Ok(Self::default_format()),
            "EXCEL" | "Excel" => Ok(Self::excel()),
            "INFORMIX_UNLOAD" | "InformixUnload" => Ok(Self::informix_unload()),
            "INFORMIX_UNLOAD_CSV" | "InformixUnloadCsv" => Ok(Self::informix_unload_csv()),
            "MYSQL" | "MySQL" => Ok(Self::mysql()),
            "POSTGRESQL_CSV" | "PostgreSQLCsv" => Ok(Self::postgresql_csv()),
            "POSTGRESQL_TEXT" | "PostgreSQLText" => Ok(Self::postgresql_text()),
            "RFC4180" => Ok(Self::rfc4180()),
            "TDF" => Ok(Self::tdf()),
            other => Err(CsvError::InvalidFormat(format!("Unknown format: {}", other))),
        }
    }

    // ---- Getters ----

    pub fn get_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn get_auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn get_comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn get_delimiter(&self) -> char {
        self.delimiter
    }

    pub fn get_escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn get_header(&self) -> Option<&[String]> {
        self.header.as_deref()
    }

    pub fn get_header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    pub fn get_ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn get_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn get_ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn get_null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn get_quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn get_quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn get_record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn get_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn get_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn get_trim(&self) -> bool {
        self.trim
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    pub fn is_mutable_records(&self) -> bool {
        self.mutable_records
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    // ---- Builder (with_*) methods ----

    pub fn with_allow_missing_column_names(self) -> Self {
        CSVFormat { allow_missing_column_names: true, ..self }
    }

    pub fn with_allow_missing_column_names_value(self, allow: bool) -> Self {
        CSVFormat { allow_missing_column_names: allow, ..self }
    }

    pub fn with_auto_flush(self, auto_flush: bool) -> Self {
        CSVFormat { auto_flush, ..self }
    }

    pub fn with_comment_marker(self, comment_marker: Option<char>) -> Self {
        CSVFormat { comment_marker, ..self }
    }

    pub fn with_delimiter(self, delimiter: char) -> Self {
        CSVFormat { delimiter, ..self }
    }

    pub fn with_escape(self, escape: Option<char>) -> Self {
        CSVFormat { escape_character: escape, ..self }
    }

    pub fn with_first_record_as_header(self) -> Self {
        CSVFormat {
            header: Some(vec![]),
            skip_header_record: true,
            ..self
        }
    }

    pub fn with_header(self, header: Option<Vec<String>>) -> Self {
        CSVFormat { header, ..self }
    }

    pub fn with_header_comments(self, header_comments: Option<Vec<String>>) -> Self {
        CSVFormat { header_comments, ..self }
    }

    pub fn with_ignore_empty_lines(self, ignore: bool) -> Self {
        CSVFormat { ignore_empty_lines: ignore, ..self }
    }

    pub fn with_ignore_header_case(self, ignore: bool) -> Self {
        CSVFormat { ignore_header_case: ignore, ..self }
    }

    pub fn with_ignore_surrounding_spaces(self, ignore: bool) -> Self {
        CSVFormat { ignore_surrounding_spaces: ignore, ..self }
    }

    pub fn with_mutable_records(self, mutable: bool) -> Self {
        CSVFormat { mutable_records: mutable, ..self }
    }

    pub fn with_null_string(self, null_string: Option<String>) -> Self {
        CSVFormat { null_string, ..self }
    }

    pub fn with_quote(self, quote: Option<char>) -> Self {
        CSVFormat { quote_character: quote, ..self }
    }

    pub fn with_quote_mode(self, mode: Option<QuoteMode>) -> Self {
        CSVFormat { quote_mode: mode, ..self }
    }

    pub fn with_record_separator(self, sep: Option<String>) -> Self {
        CSVFormat { record_separator: sep, ..self }
    }

    pub fn with_skip_header_record(self, skip: bool) -> Self {
        CSVFormat { skip_header_record: skip, ..self }
    }

    pub fn with_trailing_delimiter(self, trailing: bool) -> Self {
        CSVFormat { trailing_delimiter: trailing, ..self }
    }

    pub fn with_trim(self, trim: bool) -> Self {
        CSVFormat { trim, ..self }
    }

    /// Validates the format; returns an error if the configuration is invalid.
    pub fn validate(&self) -> Result<()> {
        if is_line_break(self.delimiter) {
            return Err(CsvError::InvalidFormat(
                "The delimiter cannot be a line break".to_string(),
            ));
        }

        if let Some(qc) = self.quote_character {
            if self.delimiter == qc {
                return Err(CsvError::InvalidFormat(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}\"')",
                    qc
                )));
            }
        }

        if let Some(ec) = self.escape_character {
            if self.delimiter == ec {
                return Err(CsvError::InvalidFormat(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    ec
                )));
            }
        }

        if let Some(cm) = self.comment_marker {
            if self.delimiter == cm {
                return Err(CsvError::InvalidFormat(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    cm
                )));
            }
        }

        if let (Some(qc), Some(cm)) = (self.quote_character, self.comment_marker) {
            if qc == cm {
                return Err(CsvError::InvalidFormat(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    cm
                )));
            }
        }

        if let (Some(ec), Some(cm)) = (self.escape_character, self.comment_marker) {
            if ec == cm {
                return Err(CsvError::InvalidFormat(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    cm
                )));
            }
        }

        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err(CsvError::InvalidFormat(
                "No quotes mode set but no escape character is set".to_string(),
            ));
        }

        // validate header
        if let Some(ref header) = self.header {
            let mut seen = std::collections::HashSet::new();
            for h in header {
                if !seen.insert(h.as_str()) {
                    let header_str = format!(
                        "[{}]",
                        header.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
                    );
                    return Err(CsvError::InvalidFormat(format!(
                        "The header contains a duplicate entry: '{}' in {}",
                        h, header_str
                    )));
                }
            }
        }

        Ok(())
    }
}
