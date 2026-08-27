use std::collections::HashSet;
use crate::constants;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;

/// Format specification for reading/writing CSV — analog of Java's CSVFormat.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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

    /// DEFAULT format: comma delimiter, CRLF, double-quote, ignore empty lines.
    pub fn default_format() -> CsvFormat {
        CsvFormatBuilder::default().build()
    }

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
            .set_trailing_data(true)
            .set_lenient_eof(true)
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
            .set_record_separator(Some("\n".to_string()))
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
            .set_delimiter(",")
            .set_escape_character(Some('"'))
            .set_quote_character(Some('"'))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .build()
    }

    /// MongoDB TSV format.
    pub fn mongodb_tsv() -> CsvFormat {
        CsvFormatBuilder::default()
            .set_delimiter("\t")
            .set_escape_character(Some('"'))
            .set_quote_character(Some('"'))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_skip_header_record(false)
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
            "rfc4180" | "RFC4180" => Ok(CsvFormat::rfc4180()),
            "excel" | "EXCEL" => Ok(CsvFormat::excel()),
            "tdf" | "TDF" => Ok(CsvFormat::tdf()),
            "mysql" | "MYSQL" => Ok(CsvFormat::mysql()),
            "oracle" | "ORACLE" => Ok(CsvFormat::oracle()),
            "postgresql-csv" | "POSTGRESQL_CSV" => Ok(CsvFormat::postgresql_csv()),
            "postgresql-text" | "POSTGRESQL_TEXT" => Ok(CsvFormat::postgresql_text()),
            "mongodb-csv" | "MONGODB_CSV" => Ok(CsvFormat::mongodb_csv()),
            "mongodb-tsv" | "MONGODB_TSV" => Ok(CsvFormat::mongodb_tsv()),
            "informix-unload" | "INFORMIX_UNLOAD" => Ok(CsvFormat::informix_unload()),
            "informix-unload-csv" | "INFORMIX_UNLOAD_CSV" => Ok(CsvFormat::informix_unload_csv()),
            other => Err(CsvError::Format(format!("Unknown format: {}", other))),
        }
    }

    // ------------------------------------------------------------------
    // Accessors (getters)
    // ------------------------------------------------------------------

    pub fn get_allow_missing_column_names(&self) -> bool { self.allow_missing_column_names }
    pub fn get_auto_flush(&self) -> bool { self.auto_flush }
    pub fn get_comment_marker(&self) -> Option<char> { self.comment_marker }
    pub fn get_delimiter(&self) -> &str { &self.delimiter }
    pub fn get_duplicate_header_mode(&self) -> DuplicateHeaderMode { self.duplicate_header_mode }
    pub fn get_escape_character(&self) -> Option<char> { self.escape_character }
    pub fn get_header_comments(&self) -> &[String] { &self.header_comments }
    pub fn get_header(&self) -> Option<&[String]> { self.headers.as_deref() }
    pub fn get_ignore_empty_lines(&self) -> bool { self.ignore_empty_lines }
    pub fn get_ignore_header_case(&self) -> bool { self.ignore_header_case }
    pub fn get_ignore_surrounding_spaces(&self) -> bool { self.ignore_surrounding_spaces }
    pub fn get_null_string(&self) -> Option<&str> { self.null_string.as_deref() }
    pub fn get_quote_character(&self) -> Option<char> { self.quote_character }
    pub fn get_quoted_null_string(&self) -> Option<&str> { self.quoted_null_string.as_deref() }
    pub fn get_quote_mode(&self) -> Option<QuoteMode> { self.quote_mode }
    pub fn get_record_separator(&self) -> Option<&str> { self.record_separator.as_deref() }
    pub fn get_skip_header_record(&self) -> bool { self.skip_header_record }
    pub fn get_lenient_eof(&self) -> bool { self.lenient_eof }
    pub fn get_trailing_data(&self) -> bool { self.trailing_data }
    pub fn get_trailing_delimiter(&self) -> bool { self.trailing_delimiter }
    pub fn get_trim(&self) -> bool { self.trim }
    pub fn get_max_rows(&self) -> i64 { self.max_rows }

    /// Returns whether the format has a comment marker set.
    pub fn is_commenting(&self) -> bool { self.comment_marker.is_some() }

    /// Returns whether the format has an escape character set.
    pub fn is_escaping(&self) -> bool { self.escape_character.is_some() }

    /// Returns whether the format has headers set.
    pub fn has_header_record(&self) -> bool { self.headers.is_some() }

    /// Returns whether the format has a null string set.
    pub fn is_null_string_defined(&self) -> bool { self.null_string.is_some() }

    // ------------------------------------------------------------------
    // Validate
    // ------------------------------------------------------------------

    /// Validates the format, returning an error if any field combination is invalid.
    /// Mirrors Java's CSVFormat.validate().
    pub fn validate(&self) -> Result<(), CsvError> {
        // quote == delimiter
        if let Some(qc) = self.quote_character {
            if self.delimiter.contains(qc) {
                return Err(CsvError::Format(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')", qc
                )));
            }
        }
        // escape == delimiter
        if let Some(ec) = self.escape_character {
            if self.delimiter.contains(ec) {
                return Err(CsvError::Format(format!(
                    "The escape character and the delimiter cannot be the same ('{}')", ec
                )));
            }
        }
        // comment == delimiter
        if let Some(cm) = self.comment_marker {
            if self.delimiter.contains(cm) {
                return Err(CsvError::Format(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')", cm
                )));
            }
        }
        // quote == comment
        if let (Some(qc), Some(cm)) = (self.quote_character, self.comment_marker) {
            if qc == cm {
                return Err(CsvError::Format(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')", cm
                )));
            }
        }
        // escape == comment
        if let (Some(ec), Some(cm)) = (self.escape_character, self.comment_marker) {
            if ec == cm {
                return Err(CsvError::Format(format!(
                    "The comment start and the escape character cannot be the same ('{}')", cm
                )));
            }
        }
        // NONE quote mode requires escape
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err(CsvError::Format(
                "Quote mode set to NONE but no escape character is set".to_string()
            ));
        }
        // Validate duplicate headers
        if let Some(ref headers) = self.headers {
            if self.duplicate_header_mode != DuplicateHeaderMode::AllowAll {
                let empty_dups_allowed = self.duplicate_header_mode == DuplicateHeaderMode::AllowEmpty;
                let mut seen: HashSet<String> = HashSet::new();
                for h in headers {
                    let blank = h.trim().is_empty();
                    let key = if blank { "".to_string() } else { h.clone() };
                    if !seen.insert(key) {
                        if !(blank && empty_dups_allowed) {
                            return Err(CsvError::Format(format!(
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

    // ------------------------------------------------------------------
    // format(values) — print a single record to a String
    // ------------------------------------------------------------------

    /// Formats the given values as a single CSV record (without trailing record separator).
    /// Mirrors Java's CSVFormat.format(Object... values).
    pub fn format(&self, values: &[Option<&str>]) -> String {
        let mut out = String::new();
        for (i, value) in values.iter().enumerate() {
            if i > 0 {
                out.push_str(&self.delimiter);
            }
            self.print_value(value, &mut out);
        }
        if self.trailing_delimiter {
            out.push_str(&self.delimiter);
        }
        out
    }

    /// Internal: appends a single field value (quoted/escaped as needed) to `buf`.
    fn print_value(&self, value: &Option<&str>, buf: &mut String) {
        let raw: &str = match value {
            None => {
                // null value → null_string or empty
                if let Some(ref ns) = self.null_string {
                    buf.push_str(ns);
                }
                return;
            }
            Some(s) => s,
        };

        let quote_mode = self.quote_mode.unwrap_or(QuoteMode::Minimal);

        match quote_mode {
            QuoteMode::None => {
                // Escape-only mode
                let escape = self.escape_character.unwrap_or('\\');
                for ch in raw.chars() {
                    if self.delimiter.contains(ch) || ch == escape {
                        buf.push(escape);
                    }
                    buf.push(ch);
                }
            }
            QuoteMode::All => {
                self.write_quoted(raw, buf);
            }
            QuoteMode::AllNonNull => {
                // value is Some so it's non-null → quote it
                self.write_quoted(raw, buf);
            }
            QuoteMode::NonNumeric => {
                // Quote if not parseable as a number
                if raw.parse::<f64>().is_err() {
                    self.write_quoted(raw, buf);
                } else {
                    buf.push_str(raw);
                }
            }
            QuoteMode::Minimal => {
                // Quote only if necessary
                if self.needs_quoting(raw) {
                    self.write_quoted(raw, buf);
                } else {
                    buf.push_str(raw);
                }
            }
        }
    }

    /// Returns true if the value needs quoting under Minimal mode.
    fn needs_quoting(&self, value: &str) -> bool {
        let quote = match self.quote_character { Some(q) => q, None => return false };
        for ch in value.chars() {
            if self.delimiter.contains(ch)
                || ch == quote
                || ch == '\r'
                || ch == '\n'
                || (self.comment_marker == Some(ch))
                || (self.escape_character == Some(ch))
            {
                return true;
            }
        }
        false
    }

    /// Writes a value surrounded by the quote character, doubling any internal quotes.
    fn write_quoted(&self, value: &str, buf: &mut String) {
        let quote = self.quote_character.unwrap_or('"');
        // Pre-reserve: value.len() chars + 2 quotes + potential extra quote chars
        buf.reserve(value.len() + 2);
        buf.push(quote);
        for ch in value.chars() {
            if ch == quote {
                // Double the quote character to escape it
                buf.push(quote);
            }
            buf.push(ch);
        }
        buf.push(quote);
    }

    // ------------------------------------------------------------------
    // Thin entry-point stubs for parse/print (delegate to CSVParser/CSVPrinter)
    // ------------------------------------------------------------------

    /// Creates a new CsvPrinter writing to the given writer.
    /// Full implementation provided when the printer task lands.
    pub fn print<W: std::io::Write>(&self, out: W) -> Result<crate::printer::CsvPrinter<W>, CsvError> {
        crate::printer::CsvPrinter::new(out, self.clone())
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
    /// Creates a builder from an existing CsvFormat.
    pub fn create_from(fmt: CsvFormat) -> Self {
        CsvFormatBuilder {
            allow_missing_column_names: fmt.allow_missing_column_names,
            auto_flush: fmt.auto_flush,
            comment_marker: fmt.comment_marker,
            delimiter: fmt.delimiter,
            duplicate_header_mode: fmt.duplicate_header_mode,
            escape_character: fmt.escape_character,
            header_comments: fmt.header_comments,
            headers: fmt.headers,
            ignore_empty_lines: fmt.ignore_empty_lines,
            ignore_header_case: fmt.ignore_header_case,
            ignore_surrounding_spaces: fmt.ignore_surrounding_spaces,
            null_string: fmt.null_string,
            quote_character: fmt.quote_character,
            quoted_null_string: fmt.quoted_null_string,
            quote_mode: fmt.quote_mode,
            record_separator: fmt.record_separator,
            skip_header_record: fmt.skip_header_record,
            lenient_eof: fmt.lenient_eof,
            trailing_data: fmt.trailing_data,
            trailing_delimiter: fmt.trailing_delimiter,
            trim: fmt.trim,
            max_rows: fmt.max_rows,
        }
    }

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
    /// Sets headers from a slice of string slices.
    pub fn set_header(mut self, v: &[&str]) -> Self {
        self.headers = Some(v.iter().map(|s| s.to_string()).collect()); self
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_format() {
        let fmt = CsvFormatBuilder::default().build();
        assert_eq!(fmt.delimiter, ",");
        assert_eq!(fmt.quote_character, Some('"'));
        assert!(fmt.ignore_empty_lines);
    }

    #[test]
    fn test_predefined_rfc4180() {
        let fmt = CsvFormat::rfc4180();
        assert!(!fmt.ignore_empty_lines);
        assert_eq!(fmt.delimiter, ",");
    }

    #[test]
    fn test_predefined_tdf() {
        let fmt = CsvFormat::tdf();
        assert_eq!(fmt.delimiter, "\t");
        assert!(fmt.ignore_surrounding_spaces);
    }

    #[test]
    fn test_predefined_mysql() {
        let fmt = CsvFormat::mysql();
        assert_eq!(fmt.delimiter, "\t");
        assert_eq!(fmt.escape_character, Some('\\'));
        assert_eq!(fmt.null_string, Some("\\N".to_string()));
        assert_eq!(fmt.quote_character, None);
    }

    #[test]
    fn test_validate_ok() {
        let fmt = CsvFormatBuilder::default().build();
        assert!(fmt.validate().is_ok());
    }

    #[test]
    fn test_validate_quote_equals_delimiter() {
        let fmt = CsvFormatBuilder::default()
            .set_quote_character(Some(','))
            .build();
        let err = fmt.validate();
        assert!(err.is_err());
        assert!(err.unwrap_err().to_string().contains("quoteChar character and the delimiter"));
    }

    #[test]
    fn test_validate_escape_equals_delimiter() {
        let fmt = CsvFormatBuilder::default()
            .set_escape_character(Some(','))
            .build();
        let err = fmt.validate();
        assert!(err.is_err());
        assert!(err.unwrap_err().to_string().contains("escape character and the delimiter"));
    }

    #[test]
    fn test_validate_comment_equals_delimiter() {
        let fmt = CsvFormatBuilder::default()
            .set_comment_marker(Some(','))
            .build();
        let err = fmt.validate();
        assert!(err.is_err());
        assert!(err.unwrap_err().to_string().contains("comment start character and the delimiter"));
    }

    #[test]
    fn test_validate_quote_equals_comment() {
        let fmt = CsvFormatBuilder::default()
            .set_quote_character(Some('#'))
            .set_comment_marker(Some('#'))
            .build();
        let err = fmt.validate();
        assert!(err.is_err());
        assert!(err.unwrap_err().to_string().contains("comment start character and the quoteChar"));
    }

    #[test]
    fn test_validate_escape_equals_comment() {
        let fmt = CsvFormatBuilder::default()
            .set_escape_character(Some('#'))
            .set_comment_marker(Some('#'))
            .build();
        let err = fmt.validate();
        assert!(err.is_err());
        assert!(err.unwrap_err().to_string().contains("comment start and the escape character"));
    }

    #[test]
    fn test_validate_none_mode_without_escape() {
        let fmt = CsvFormatBuilder::default()
            .set_quote_mode(Some(QuoteMode::None))
            .set_escape_character(None)
            .set_quote_character(None)
            .build();
        let err = fmt.validate();
        assert!(err.is_err());
        assert!(err.unwrap_err().to_string().contains("Quote mode set to NONE"));
    }

    #[test]
    fn test_validate_duplicate_header_disallow() {
        let fmt = CsvFormatBuilder::default()
            .set_header(&["a", "b", "a"])
            .set_duplicate_header_mode(DuplicateHeaderMode::Disallow)
            .build();
        let err = fmt.validate();
        assert!(err.is_err());
        assert!(err.unwrap_err().to_string().contains("duplicate name"));
    }

    #[test]
    fn test_validate_duplicate_header_allow_empty() {
        // empty duplicates allowed under AllowEmpty
        let fmt = CsvFormatBuilder::default()
            .set_header(&["", ""])
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowEmpty)
            .build();
        assert!(fmt.validate().is_ok());
    }

    #[test]
    fn test_format_simple() {
        let fmt = CsvFormatBuilder::default().build();
        let result = fmt.format(&[Some("a"), Some("b"), Some("c")]);
        assert_eq!(result, "a,b,c");
    }

    #[test]
    fn test_format_with_quotes() {
        let fmt = CsvFormatBuilder::default().build();
        let result = fmt.format(&[Some("a,b"), Some("c")]);
        assert_eq!(result, "\"a,b\",c");
    }

    #[test]
    fn test_format_null_value() {
        let fmt = CsvFormatBuilder::default()
            .set_null_string(Some("NULL".to_string()))
            .build();
        let result = fmt.format(&[None, Some("x")]);
        assert_eq!(result, "NULL,x");
    }

    #[test]
    fn test_format_tab_delimited() {
        let fmt = CsvFormat::tdf();
        let result = fmt.format(&[Some("a"), Some("b")]);
        assert_eq!(result, "a\tb");
    }

    #[test]
    fn test_partial_eq() {
        let a = CsvFormat::rfc4180();
        let b = CsvFormat::rfc4180();
        assert_eq!(a, b);
    }

    #[test]
    fn test_builder_create_from() {
        let fmt = CsvFormat::excel();
        let rebuilt = CsvFormatBuilder::create_from(fmt.clone()).build();
        assert_eq!(fmt, rebuilt);
    }

    #[test]
    fn test_getters() {
        let fmt = CsvFormatBuilder::default()
            .set_comment_marker(Some('#'))
            .set_null_string(Some("NULL".to_string()))
            .build();
        assert_eq!(fmt.get_comment_marker(), Some('#'));
        assert_eq!(fmt.get_null_string(), Some("NULL"));
        assert!(fmt.is_commenting());
        assert!(fmt.is_null_string_defined());
    }
}
