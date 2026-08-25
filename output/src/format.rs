use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::{CsvError, Result};
use crate::quote_mode::QuoteMode;

/// Specifies the format of a CSV file for parsing and writing.
/// Analogous to Java's CSVFormat.
#[derive(Debug, Clone, PartialEq)]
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
    /// Returns the DEFAULT predefined format.
    /// Comma delimiter, double-quote, CRLF, ignore empty lines, MINIMAL quoting.
    pub fn default_format() -> Self {
        Builder::create().build().unwrap()
    }

    /// Returns the EXCEL predefined format.
    pub fn excel() -> Self {
        Self::default_format().builder()
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .set_trailing_data(true)
            .set_lenient_eof(true)
            .build()
            .unwrap()
    }

    /// Returns the INFORMIX_UNLOAD predefined format.
    pub fn informix_unload() -> Self {
        Self::default_format().builder()
            .set_delimiter(crate::constants::PIPE.to_string())
            .set_escape(Some(crate::constants::BACKSLASH))
            .set_quote(Some(crate::constants::DOUBLE_QUOTE_CHAR))
            .set_record_separator(Some(crate::constants::LF.to_string()))
            .build()
            .unwrap()
    }

    /// Returns the INFORMIX_UNLOAD_CSV predefined format.
    pub fn informix_unload_csv() -> Self {
        Self::default_format().builder()
            .set_delimiter(crate::constants::COMMA.to_string())
            .set_quote(Some(crate::constants::DOUBLE_QUOTE_CHAR))
            .set_record_separator(Some(crate::constants::LF.to_string()))
            .build()
            .unwrap()
    }

    /// Returns the MONGODB_CSV predefined format.
    pub fn mongodb_csv() -> Self {
        Self::default_format().builder()
            .set_delimiter(crate::constants::COMMA.to_string())
            .set_escape(Some(crate::constants::DOUBLE_QUOTE_CHAR))
            .set_quote(Some(crate::constants::DOUBLE_QUOTE_CHAR))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap()
    }

    /// Returns the MONGODB_TSV predefined format.
    pub fn mongodb_tsv() -> Self {
        Self::default_format().builder()
            .set_delimiter(crate::constants::TAB.to_string())
            .set_escape(Some(crate::constants::DOUBLE_QUOTE_CHAR))
            .set_quote(Some(crate::constants::DOUBLE_QUOTE_CHAR))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_skip_header_record(false)
            .build()
            .unwrap()
    }

    /// Returns the MYSQL predefined format.
    pub fn mysql() -> Self {
        Self::default_format().builder()
            .set_delimiter(crate::constants::TAB.to_string())
            .set_escape(Some(crate::constants::BACKSLASH))
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .set_record_separator(Some(crate::constants::LF.to_string()))
            .set_null_string(Some(crate::constants::SQL_NULL_STRING.to_string()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap()
    }

    /// Returns the ORACLE predefined format.
    pub fn oracle() -> Self {
        // Oracle uses System.lineSeparator() — on Linux that's "\n"
        let line_sep = "\n".to_string();
        Self::default_format().builder()
            .set_delimiter(crate::constants::COMMA.to_string())
            .set_escape(Some(crate::constants::BACKSLASH))
            .set_ignore_empty_lines(false)
            .set_quote(Some(crate::constants::DOUBLE_QUOTE_CHAR))
            .set_null_string(Some(crate::constants::SQL_NULL_STRING.to_string()))
            .set_trim(true)
            .set_record_separator(Some(line_sep))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap()
    }

    /// Returns the POSTGRESQL_CSV predefined format.
    pub fn postgresql_csv() -> Self {
        Self::default_format().builder()
            .set_delimiter(crate::constants::COMMA.to_string())
            .set_escape(None)
            .set_ignore_empty_lines(false)
            .set_quote(Some(crate::constants::DOUBLE_QUOTE_CHAR))
            .set_record_separator(Some(crate::constants::LF.to_string()))
            .set_null_string(Some(crate::constants::EMPTY.to_string()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap()
    }

    /// Returns the POSTGRESQL_TEXT predefined format.
    pub fn postgresql_text() -> Self {
        Self::default_format().builder()
            .set_delimiter(crate::constants::TAB.to_string())
            .set_escape(Some(crate::constants::BACKSLASH))
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .set_record_separator(Some(crate::constants::LF.to_string()))
            .set_null_string(Some(crate::constants::SQL_NULL_STRING.to_string()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap()
    }

    /// Returns the RFC4180 predefined format.
    pub fn rfc4180() -> Self {
        Self::default_format().builder()
            .set_ignore_empty_lines(false)
            .build()
            .unwrap()
    }

    /// Returns the TDF predefined format.
    pub fn tdf() -> Self {
        Self::default_format().builder()
            .set_delimiter(crate::constants::TAB.to_string())
            .set_ignore_surrounding_spaces(true)
            .build()
            .unwrap()
    }

    /// Return a new Builder initialized from this format.
    pub fn builder(&self) -> Builder {
        Builder::from_format(self.clone())
    }

    // ---- Getters ----

    /// Return the delimiter string.
    pub fn get_delimiter(&self) -> &str {
        &self.delimiter
    }

    /// Return the delimiter string (alias).
    pub fn get_delimiter_string(&self) -> &str {
        &self.delimiter
    }

    /// Return the comment marker, if any.
    pub fn get_comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    /// Return the escape character, if any.
    pub fn get_escape_character(&self) -> Option<char> {
        self.escape_character
    }

    /// Return the quote character, if any.
    pub fn get_quote_character(&self) -> Option<char> {
        self.quote_character
    }

    /// Return the quote mode, if any.
    pub fn get_quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    /// Return the record separator string, if any.
    pub fn get_record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    /// Return the null string, if any.
    pub fn get_null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    /// Return the header names, if any.
    pub fn get_header(&self) -> Option<&[String]> {
        self.headers.as_deref()
    }

    /// Return the header comments.
    pub fn get_header_comments(&self) -> &[String] {
        &self.header_comments
    }

    /// Return whether missing column names are allowed.
    pub fn get_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    /// Return the duplicate header mode.
    pub fn get_duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    /// Return whether lenient EOF is enabled.
    pub fn get_lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    /// Return whether trailing data is allowed.
    pub fn get_trailing_data(&self) -> bool {
        self.trailing_data
    }

    /// Return whether a trailing delimiter is appended.
    pub fn get_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    /// Return the maximum number of rows (0 = unlimited).
    pub fn get_max_rows(&self) -> i64 {
        self.max_rows
    }

    /// Return whether header case is ignored.
    pub fn get_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    /// Return whether auto flush is enabled.
    pub fn get_auto_flush(&self) -> bool {
        self.auto_flush
    }

    /// Return whether empty lines are ignored.
    pub fn get_ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    /// Return whether surrounding spaces are ignored.
    pub fn get_ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    /// Return whether values are trimmed.
    pub fn get_trim(&self) -> bool {
        self.trim
    }

    /// Return whether the header record is skipped on output.
    pub fn get_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    // ---- Predicates ----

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

    // ---- Legacy aliases ----

    /// Alias for get_delimiter.
    pub fn delimiter(&self) -> &str {
        &self.delimiter
    }

    /// Alias for get_comment_marker.
    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    /// Alias for get_escape_character.
    pub fn escape_character(&self) -> Option<char> {
        self.escape_character
    }

    /// Alias for get_quote_character.
    pub fn quote_character(&self) -> Option<char> {
        self.quote_character
    }

    /// Alias for get_quote_mode.
    pub fn quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    /// Alias for get_record_separator.
    pub fn record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    /// Alias for get_null_string.
    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    /// Alias for get_header.
    pub fn header_names(&self) -> Option<&[String]> {
        self.headers.as_deref()
    }
}

impl std::fmt::Display for CsvFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "CSVFormat[delimiter={:?}, quoteChar={:?}, quoteMode={:?}, commentStart={:?}, \
             escape={:?}, ignoreSurroundingSpaces={}, ignoreEmptyLines={}, \
             recordSeparator={:?}, nullString={:?}, headers={:?}, \
             skipHeaderRecord={}, allowMissingColumnNames={}, lenientEof={}, \
             trailingData={}, trailingDelimiter={}, trim={}, maxRows={}, \
             ignoreHeaderCase={}, autoFlush={}, duplicateHeaderMode={:?}]",
            self.delimiter,
            self.quote_character,
            self.quote_mode,
            self.comment_marker,
            self.escape_character,
            self.ignore_surrounding_spaces,
            self.ignore_empty_lines,
            self.record_separator,
            self.null_string,
            self.headers,
            self.skip_header_record,
            self.allow_missing_column_names,
            self.lenient_eof,
            self.trailing_data,
            self.trailing_delimiter,
            self.trim,
            self.max_rows,
            self.ignore_header_case,
            self.auto_flush,
            self.duplicate_header_mode,
        )
    }
}

/// Builder for CsvFormat, analogous to Java's CSVFormat.Builder.
#[derive(Debug, Clone)]
pub struct Builder {
    format: CsvFormat,
}

fn is_line_break(c: char) -> bool {
    c == crate::constants::LF || c == crate::constants::CR
}

fn delimiter_contains(delimiter: &str, c: char) -> bool {
    delimiter.contains(c)
}

impl Builder {
    /// Create a builder with default settings (mirrors Java Builder.create()).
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
                quoted_null_string: {
                    // default: '"' + "" + '"' (null_string is None -> "")
                    Some(format!("{}{}{}",
                        crate::constants::DOUBLE_QUOTE_CHAR,
                        "",
                        crate::constants::DOUBLE_QUOTE_CHAR))
                },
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
        self.validate()?;
        Ok(self.format)
    }

    /// Alias for build().unwrap() — mirrors Java's Supplier<CSVFormat>.get().
    pub fn get(self) -> CsvFormat {
        self.build().expect("CSVFormat validation failed")
    }

    fn validate(&self) -> Result<()> {
        let fmt = &self.format;
        // delimiter must not be empty
        if fmt.delimiter.is_empty() {
            return Err(CsvError::new("The delimiter cannot be empty"));
        }
        // delimiter must not contain line breaks
        for c in fmt.delimiter.chars() {
            if is_line_break(c) {
                return Err(CsvError::new("The delimiter cannot be a line break"));
            }
        }
        // comment marker must not be a line break
        if let Some(c) = fmt.comment_marker {
            if is_line_break(c) {
                return Err(CsvError::new("The comment start marker character cannot be a line break"));
            }
        }
        // escape char must not be a line break
        if let Some(c) = fmt.escape_character {
            if is_line_break(c) {
                return Err(CsvError::new("The escape character cannot be a line break"));
            }
        }
        // quote char must not be a line break
        if let Some(c) = fmt.quote_character {
            if is_line_break(c) {
                return Err(CsvError::new("The quoteCharacter cannot be a line break"));
            }
        }
        // quote char same as delimiter
        if let Some(qc) = fmt.quote_character {
            if delimiter_contains(&fmt.delimiter, qc) {
                return Err(CsvError::new(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')", qc
                )));
            }
        }
        // escape char same as delimiter
        if let Some(ec) = fmt.escape_character {
            if delimiter_contains(&fmt.delimiter, ec) {
                return Err(CsvError::new(format!(
                    "The escape character and the delimiter cannot be the same ('{}')", ec
                )));
            }
        }
        // comment marker same as delimiter
        if let Some(cm) = fmt.comment_marker {
            if delimiter_contains(&fmt.delimiter, cm) {
                return Err(CsvError::new(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')", cm
                )));
            }
        }
        // quote char same as comment marker
        if let (Some(qc), Some(cm)) = (fmt.quote_character, fmt.comment_marker) {
            if qc == cm {
                return Err(CsvError::new(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')", cm
                )));
            }
        }
        // escape char same as comment marker
        if let (Some(ec), Some(cm)) = (fmt.escape_character, fmt.comment_marker) {
            if ec == cm {
                return Err(CsvError::new(format!(
                    "The comment start and the escape character cannot be the same ('{}')", cm
                )));
            }
        }
        // NONE mode requires escape
        if fmt.escape_character.is_none() && fmt.quote_mode == Some(QuoteMode::None_) {
            return Err(CsvError::new(
                "Quote mode set to NONE but no escape character is set"
            ));
        }
        // Duplicate header validation
        if let Some(ref headers) = fmt.headers {
            if fmt.duplicate_header_mode != DuplicateHeaderMode::AllowAll {
                use std::collections::HashSet;
                let mut seen: HashSet<String> = HashSet::new();
                let allow_empty_dups = fmt.duplicate_header_mode == DuplicateHeaderMode::AllowEmpty;
                for h in headers {
                    let blank = h.trim().is_empty();
                    let key = if blank { String::new() } else { h.clone() };
                    let already = !seen.insert(key.clone());
                    if already && !(blank && allow_empty_dups) {
                        return Err(CsvError::new(format!(
                            "The header contains a duplicate name: \"{}\" in {:?}. \
                             If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                            h, headers
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    // ---- Setters ----

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.format.allow_missing_column_names = v;
        self
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.format.auto_flush = v;
        self
    }

    pub fn set_comment_marker(mut self, v: Option<char>) -> Self {
        self.format.comment_marker = v;
        self
    }

    pub fn set_delimiter(mut self, v: impl Into<String>) -> Self {
        let s: String = v.into();
        self.format.delimiter = s;
        self
    }

    pub fn set_duplicate_header_mode(mut self, v: DuplicateHeaderMode) -> Self {
        self.format.duplicate_header_mode = v;
        self
    }

    pub fn set_escape(mut self, v: Option<char>) -> Self {
        self.format.escape_character = v;
        self
    }

    pub fn set_header(mut self, v: Option<Vec<String>>) -> Self {
        self.format.headers = v;
        self
    }

    pub fn set_header_comments(mut self, v: Vec<String>) -> Self {
        self.format.header_comments = v;
        self
    }

    pub fn set_ignore_empty_lines(mut self, v: bool) -> Self {
        self.format.ignore_empty_lines = v;
        self
    }

    pub fn set_ignore_header_case(mut self, v: bool) -> Self {
        self.format.ignore_header_case = v;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.format.ignore_surrounding_spaces = v;
        self
    }

    pub fn set_lenient_eof(mut self, v: bool) -> Self {
        self.format.lenient_eof = v;
        self
    }

    pub fn set_max_rows(mut self, v: i64) -> Self {
        self.format.max_rows = v;
        self
    }

    pub fn set_null_string(mut self, v: Option<String>) -> Self {
        self.format.null_string = v;
        // update quotedNullString
        self = self.update_quoted_null_string();
        self
    }

    pub fn set_quote(mut self, v: Option<char>) -> Self {
        self.format.quote_character = v;
        self = self.update_quoted_null_string();
        self
    }

    pub fn set_quote_mode(mut self, v: Option<QuoteMode>) -> Self {
        self.format.quote_mode = v;
        self
    }

    pub fn set_record_separator(mut self, v: Option<String>) -> Self {
        self.format.record_separator = v;
        self
    }

    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.format.skip_header_record = v;
        self
    }

    pub fn set_trailing_data(mut self, v: bool) -> Self {
        self.format.trailing_data = v;
        self
    }

    pub fn set_trailing_delimiter(mut self, v: bool) -> Self {
        self.format.trailing_delimiter = v;
        self
    }

    pub fn set_trim(mut self, v: bool) -> Self {
        self.format.trim = v;
        self
    }

    fn update_quoted_null_string(mut self) -> Self {
        let quote = self.format.quote_character.unwrap_or(crate::constants::DOUBLE_QUOTE_CHAR);
        let null_s = self.format.null_string.as_deref().unwrap_or("");
        self.format.quoted_null_string = Some(format!("{}{}{}", quote, null_s, quote));
        self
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
        match self {
            Predefined::Default => CsvFormat::default_format(),
            Predefined::Excel => CsvFormat::excel(),
            Predefined::InformixUnload => CsvFormat::informix_unload(),
            Predefined::InformixUnloadCsv => CsvFormat::informix_unload_csv(),
            Predefined::MongodbCsv => CsvFormat::mongodb_csv(),
            Predefined::MongodbTsv => CsvFormat::mongodb_tsv(),
            Predefined::Mysql => CsvFormat::mysql(),
            Predefined::Oracle => CsvFormat::oracle(),
            Predefined::PostgresqlCsv => CsvFormat::postgresql_csv(),
            Predefined::PostgresqlText => CsvFormat::postgresql_text(),
            Predefined::Rfc4180 => CsvFormat::rfc4180(),
            Predefined::Tdf => CsvFormat::tdf(),
        }
    }

    /// Look up a predefined format by name (case-insensitive).
    pub fn value_of(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "default" => Some(Predefined::Default),
            "excel" => Some(Predefined::Excel),
            "informixunload" => Some(Predefined::InformixUnload),
            "informixunloadcsv" => Some(Predefined::InformixUnloadCsv),
            "mongodbcsv" => Some(Predefined::MongodbCsv),
            "mongodbtsv" => Some(Predefined::MongodbTsv),
            "mysql" => Some(Predefined::Mysql),
            "oracle" => Some(Predefined::Oracle),
            "postgresqlcsv" => Some(Predefined::PostgresqlCsv),
            "postgresqltext" => Some(Predefined::PostgresqlText),
            "rfc4180" => Some(Predefined::Rfc4180),
            "tdf" => Some(Predefined::Tdf),
            _ => None,
        }
    }
}
