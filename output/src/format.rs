use crate::constants;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;

/// Format specification for reading/writing CSV — analog of Java's CSVFormat.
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
    /// Returns a new Builder initialized to DEFAULT settings.
    pub fn builder() -> CsvFormatBuilder {
        CsvFormatBuilder::default()
    }

    // ------------------------------------------------------------------
    // Predefined formats
    // ------------------------------------------------------------------

    /// RFC 4180 format.
    pub fn rfc4180() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_ignore_empty_lines(false)
            .build()
    }

    /// Excel format.
    pub fn excel() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .build()
    }

    /// TDF (tab-delimited) format.
    pub fn tdf() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_delimiter("\t")
            .set_ignore_surrounding_spaces(true)
            .build()
    }

    /// MySQL format.
    pub fn mysql() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_delimiter("\t")
            .set_escape_character(Some('\\'))
            .set_ignore_empty_lines(false)
            .set_quote_character(None)
            .set_record_separator(Some("\n".to_string()))
            .set_null_string(Some("\\N".to_string()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
    }

    /// Oracle format.
    pub fn oracle() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_delimiter(",")
            .set_escape_character(Some('\\'))
            .set_ignore_empty_lines(false)
            .set_quote_character(Some('"'))
            .set_null_string(Some("\\N".to_string()))
            .set_trim(true)
            .set_record_separator(Some("\n".to_string()))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .build()
    }

    /// PostgreSQL CSV format.
    pub fn postgresql_csv() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_ignore_empty_lines(false)
            .set_null_string(Some("".to_string()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
    }

    /// PostgreSQL text format.
    pub fn postgresql_text() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_delimiter("\t")
            .set_escape_character(Some('\\'))
            .set_ignore_empty_lines(false)
            .set_quote_character(None)
            .set_null_string(Some("\\N".to_string()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
    }

    /// MongoDB CSV format.
    pub fn mongodb_csv() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .build()
    }

    /// MongoDB TSV format.
    pub fn mongodb_tsv() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_delimiter("\t")
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .build()
    }

    /// Informix UNLOAD format.
    pub fn informix_unload() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_delimiter("|")
            .set_escape_character(Some('\\'))
            .set_quote_character(Some('"'))
            .set_record_separator(Some("\n".to_string()))
            .build()
    }

    /// Informix UNLOAD CSV format.
    pub fn informix_unload_csv() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_delimiter(",")
            .set_quote_character(Some('"'))
            .set_record_separator(Some("\n".to_string()))
            .build()
    }

    /// Returns the format matching the given name, or an error.
    pub fn from_name(name: &str) -> Result<CsvFormat, CsvError> {
        match name {
            "default" => Ok(CsvFormatBuilder::default().build()),
            "rfc4180" => Ok(CsvFormat::rfc4180()),
            "excel" => Ok(CsvFormat::excel()),
            "tdf" => Ok(CsvFormat::tdf()),
            "mysql" => Ok(CsvFormat::mysql()),
            "oracle" => Ok(CsvFormat::oracle()),
            "postgresql-csv" => Ok(CsvFormat::postgresql_csv()),
            "postgresql-text" => Ok(CsvFormat::postgresql_text()),
            "mongodb-csv" => Ok(CsvFormat::mongodb_csv()),
            "mongodb-tsv" => Ok(CsvFormat::mongodb_tsv()),
            "informix-unload" => Ok(CsvFormat::informix_unload()),
            "informix-unload-csv" => Ok(CsvFormat::informix_unload_csv()),
            other => Err(CsvError::Format(format!("Unknown format: {}", other))),
        }
    }
}

// ------------------------------------------------------------------
// Builder
// ------------------------------------------------------------------

/// Builder for CsvFormat.
#[derive(Debug, Clone)]
pub struct CsvFormatBuilder {
    allow_missing_column_names: bool,
    auto_flush: bool,
    comment_marker: Option<char>,
    delimiter: String,
    duplicate_header_mode: DuplicateHeaderMode,
    escape_character: Option<char>,
    header_comments: Vec<String>,
    headers: Option<Vec<String>>,
    ignore_empty_lines: bool,
    ignore_header_case: bool,
    ignore_surrounding_spaces: bool,
    null_string: Option<String>,
    quote_character: Option<char>,
    quoted_null_string: Option<String>,
    quote_mode: Option<QuoteMode>,
    record_separator: Option<String>,
    skip_header_record: bool,
    lenient_eof: bool,
    trailing_data: bool,
    trailing_delimiter: bool,
    trim: bool,
    max_rows: i64,
}

impl Default for CsvFormatBuilder {
    fn default() -> Self {
        CsvFormatBuilder {
            allow_missing_column_names: false,
            auto_flush: false,
            comment_marker: None,
            delimiter: constants::COMMA.to_string(),
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            escape_character: None,
            header_comments: Vec::new(),
            headers: None,
            ignore_empty_lines: true,
            ignore_header_case: false,
            ignore_surrounding_spaces: false,
            null_string: None,
            quote_character: Some(constants::DOUBLE_QUOTE_CHAR),
            quoted_null_string: None,
            quote_mode: None,
            record_separator: Some(constants::CRLF.to_string()),
            skip_header_record: false,
            lenient_eof: false,
            trailing_data: false,
            trailing_delimiter: false,
            trim: false,
            max_rows: 0,
        }
    }
}

impl CsvFormatBuilder {
    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v; self
    }
    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.auto_flush = v; self
    }
    pub fn set_comment_marker(mut self, v: Option<char>) -> Self {
        self.comment_marker = v; self
    }
    pub fn set_delimiter(mut self, v: &str) -> Self {
        self.delimiter = v.to_string(); self
    }
    pub fn set_duplicate_header_mode(mut self, v: DuplicateHeaderMode) -> Self {
        self.duplicate_header_mode = v; self
    }
    pub fn set_escape_character(mut self, v: Option<char>) -> Self {
        self.escape_character = v; self
    }
    pub fn set_header_comments(mut self, v: Vec<String>) -> Self {
        self.header_comments = v; self
    }
    pub fn set_headers(mut self, v: Option<Vec<String>>) -> Self {
        self.headers = v; self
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
    pub fn set_null_string(mut self, v: Option<String>) -> Self {
        self.null_string = v; self
    }
    pub fn set_quote_character(mut self, v: Option<char>) -> Self {
        self.quote_character = v; self
    }
    pub fn set_quote_mode(mut self, v: Option<QuoteMode>) -> Self {
        self.quote_mode = v; self
    }
    pub fn set_record_separator(mut self, v: Option<String>) -> Self {
        self.record_separator = v; self
    }
    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.skip_header_record = v; self
    }
    pub fn set_lenient_eof(mut self, v: bool) -> Self {
        self.lenient_eof = v; self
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
    pub fn set_max_rows(mut self, v: i64) -> Self {
        self.max_rows = v; self
    }

    /// Builds the CsvFormat.
    pub fn build(self) -> CsvFormat {
        let quoted_null_string = match (&self.null_string, self.quote_character) {
            (Some(ns), Some(qc)) => Some(format!("{}{}{}", qc, ns, qc)),
            _ => None,
        };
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
            null_string: self.null_string,
            quote_character: self.quote_character,
            quoted_null_string,
            quote_mode: self.quote_mode,
            record_separator: self.record_separator,
            skip_header_record: self.skip_header_record,
            lenient_eof: self.lenient_eof,
            trailing_data: self.trailing_data,
            trailing_delimiter: self.trailing_delimiter,
            trim: self.trim,
            max_rows: self.max_rows,
        }
    }
}
