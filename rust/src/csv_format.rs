use crate::constants::{
    BACKSLASH, COMMA, CRLF, DOUBLE_QUOTE_CHAR, EMPTY, LF, PIPE, TAB,
};
use crate::quote_mode::QuoteMode;

fn is_line_break_char(c: char) -> bool {
    c == '\n' || c == '\r'
}

fn is_line_break(c: Option<char>) -> bool {
    c.map(is_line_break_char).unwrap_or(false)
}

/// Specifies the format of a CSV file.
///
/// This struct is immutable. Use the fluent `withX` methods or the [`Builder`]
/// to create variations.
#[derive(Debug, Clone, PartialEq)]
pub struct CsvFormat {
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

impl CsvFormat {
    #[allow(clippy::too_many_arguments)]
    fn new(
        delimiter: char,
        quote_character: Option<char>,
        quote_mode: Option<QuoteMode>,
        comment_marker: Option<char>,
        escape_character: Option<char>,
        ignore_surrounding_spaces: bool,
        ignore_empty_lines: bool,
        record_separator: Option<&str>,
        null_string: Option<&str>,
        header_comments: Option<Vec<String>>,
        header: Option<Vec<String>>,
        skip_header_record: bool,
        allow_missing_column_names: bool,
        ignore_header_case: bool,
        trim: bool,
        trailing_delimiter: bool,
        auto_flush: bool,
        mutable_records: bool,
    ) -> Self {
        let fmt = CsvFormat {
            delimiter,
            quote_character,
            quote_mode,
            comment_marker,
            escape_character,
            ignore_surrounding_spaces,
            ignore_empty_lines,
            record_separator: record_separator.map(|s| s.to_string()),
            null_string: null_string.map(|s| s.to_string()),
            header_comments,
            header,
            skip_header_record,
            allow_missing_column_names,
            ignore_header_case,
            trim,
            trailing_delimiter,
            auto_flush,
            mutable_records,
        };
        fmt.validate().expect("CSVFormat validation failed");
        fmt
    }

    /// Creates a new CSV format with only the delimiter set; all other fields are None/false.
    pub fn new_format(delimiter: char) -> Self {
        CsvFormat::new(
            delimiter,
            None, None, None, None,
            false, false,
            None, None, None, None,
            false, false, false, false, false, false, false,
        )
    }

    /// Standard comma-separated format (DEFAULT):
    /// delimiter=',', quote='"', record_separator=CRLF, ignore_empty_lines=true
    pub fn default_format() -> Self {
        CsvFormat::new(
            COMMA,
            Some(DOUBLE_QUOTE_CHAR),
            None,
            None,
            None,
            false,
            true,
            Some(CRLF),
            None,
            None,
            None,
            false, false, false, false, false, false, false,
        )
    }

    /// Excel format: DEFAULT + ignore_empty_lines=false + allow_missing_column_names=true
    pub fn excel() -> Self {
        CsvFormat::default_format()
            .with_ignore_empty_lines(false)
            .with_allow_missing_column_names(true)
    }

    /// Informix UNLOAD format (pipe-delimited, LF, backslash escape, double-quote)
    pub fn informix_unload() -> Self {
        CsvFormat::default_format()
            .with_delimiter(PIPE)
            .with_escape(Some(BACKSLASH))
            .with_quote(Some(DOUBLE_QUOTE_CHAR))
            .with_record_separator_str(Some(&(LF.to_string())))
    }

    /// Informix UNLOAD CSV format (comma-delimited, LF, double-quote, no escape)
    pub fn informix_unload_csv() -> Self {
        CsvFormat::default_format()
            .with_delimiter(COMMA)
            .with_quote(Some(DOUBLE_QUOTE_CHAR))
            .with_record_separator_str(Some(&(LF.to_string())))
    }

    /// MySQL format: tab-delimited, no quote, LF, backslash escape, null="\\N", ALL_NON_NULL
    pub fn mysql() -> Self {
        CsvFormat::default_format()
            .with_delimiter(TAB)
            .with_escape(Some(BACKSLASH))
            .with_ignore_empty_lines(false)
            .with_quote(None)
            .with_record_separator_str(Some(&(LF.to_string())))
            .with_null_string(Some("\\N"))
            .with_quote_mode(Some(QuoteMode::AllNonNull))
    }

    /// PostgreSQL CSV format: comma-delimited, double-quote, LF, double-quote escape, null="", ALL_NON_NULL
    pub fn postgresql_csv() -> Self {
        CsvFormat::default_format()
            .with_delimiter(COMMA)
            .with_escape(Some(DOUBLE_QUOTE_CHAR))
            .with_ignore_empty_lines(false)
            .with_quote(Some(DOUBLE_QUOTE_CHAR))
            .with_record_separator_str(Some(&(LF.to_string())))
            .with_null_string(Some(EMPTY))
            .with_quote_mode(Some(QuoteMode::AllNonNull))
    }

    /// PostgreSQL TEXT format: tab-delimited, double-quote, LF, double-quote escape, null="\\N", ALL_NON_NULL
    pub fn postgresql_text() -> Self {
        CsvFormat::default_format()
            .with_delimiter(TAB)
            .with_escape(Some(DOUBLE_QUOTE_CHAR))
            .with_ignore_empty_lines(false)
            .with_quote(Some(DOUBLE_QUOTE_CHAR))
            .with_record_separator_str(Some(&(LF.to_string())))
            .with_null_string(Some("\\N"))
            .with_quote_mode(Some(QuoteMode::AllNonNull))
    }

    /// RFC4180 format: DEFAULT + ignore_empty_lines=false
    pub fn rfc4180() -> Self {
        CsvFormat::default_format().with_ignore_empty_lines(false)
    }

    /// TDF (Tab-Delimited Format): tab delimiter, double-quote, CRLF, ignore_surrounding_spaces=true
    pub fn tdf() -> Self {
        CsvFormat::default_format()
            .with_delimiter(TAB)
            .with_ignore_surrounding_spaces(true)
    }

    // ---- Getters ----

    pub fn get_delimiter(&self) -> char {
        self.delimiter
    }

    pub fn get_quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn get_quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn get_comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn get_escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn get_ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn get_ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn get_record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn get_null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn get_header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    pub fn get_header(&self) -> Option<&[String]> {
        self.header.as_deref()
    }

    pub fn get_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn get_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn get_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn get_trim(&self) -> bool {
        self.trim
    }

    pub fn get_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn get_auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn get_mutable_records(&self) -> bool {
        self.mutable_records
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    // ---- Validation ----

    pub fn validate(&self) -> Result<(), String> {
        if is_line_break_char(self.delimiter) {
            return Err("The delimiter cannot be a line break".to_string());
        }
        if let Some(q) = self.quote_character {
            if self.delimiter == q {
                return Err(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    q
                ));
            }
        }
        if let Some(e) = self.escape_character {
            if self.delimiter == e {
                return Err(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    e
                ));
            }
        }
        if let Some(c) = self.comment_marker {
            if self.delimiter == c {
                return Err(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    c
                ));
            }
        }
        if let (Some(q), Some(c)) = (self.quote_character, self.comment_marker) {
            if q == c {
                return Err(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    c
                ));
            }
        }
        if let (Some(e), Some(c)) = (self.escape_character, self.comment_marker) {
            if e == c {
                return Err(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    c
                ));
            }
        }
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err("No quotes mode set but no escape character is set".to_string());
        }
        if let Some(ref headers) = self.header {
            let mut seen = std::collections::HashSet::new();
            for h in headers {
                if !seen.insert(h.as_str()) {
                    return Err(format!(
                        "The header contains a duplicate entry: '{}' in {:?}",
                        h, headers
                    ));
                }
            }
        }
        Ok(())
    }

    // ---- Fluent withX builders ----

    pub fn with_allow_missing_column_names(&self, allow: bool) -> Self {
        let mut f = self.clone();
        f.allow_missing_column_names = allow;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_auto_flush(&self, auto_flush: bool) -> Self {
        let mut f = self.clone();
        f.auto_flush = auto_flush;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_comment_marker(&self, marker: Option<char>) -> Self {
        if is_line_break(marker) {
            panic!("The comment start marker character cannot be a line break");
        }
        let mut f = self.clone();
        f.comment_marker = marker;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_delimiter(&self, delimiter: char) -> Self {
        if is_line_break_char(delimiter) {
            panic!("The delimiter cannot be a line break");
        }
        let mut f = self.clone();
        f.delimiter = delimiter;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_escape(&self, escape: Option<char>) -> Self {
        if is_line_break(escape) {
            panic!("The escape character cannot be a line break");
        }
        let mut f = self.clone();
        f.escape_character = escape;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_first_record_as_header(&self) -> Self {
        self.with_header(Some(vec![])).with_skip_header_record(true)
    }

    pub fn with_header(&self, header: Option<Vec<String>>) -> Self {
        let mut f = self.clone();
        f.header = header;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_header_comments(&self, comments: Option<Vec<String>>) -> Self {
        let mut f = self.clone();
        f.header_comments = comments;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_ignore_empty_lines(&self, ignore: bool) -> Self {
        let mut f = self.clone();
        f.ignore_empty_lines = ignore;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_ignore_header_case(&self, ignore: bool) -> Self {
        let mut f = self.clone();
        f.ignore_header_case = ignore;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_ignore_surrounding_spaces(&self, ignore: bool) -> Self {
        let mut f = self.clone();
        f.ignore_surrounding_spaces = ignore;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_mutable_records(&self, mutable: bool) -> Self {
        let mut f = self.clone();
        f.mutable_records = mutable;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_null_string(&self, null_string: Option<&str>) -> Self {
        let mut f = self.clone();
        f.null_string = null_string.map(|s| s.to_string());
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_quote(&self, quote: Option<char>) -> Self {
        if is_line_break(quote) {
            panic!("The quoteChar cannot be a line break");
        }
        let mut f = self.clone();
        f.quote_character = quote;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_quote_mode(&self, mode: Option<QuoteMode>) -> Self {
        let mut f = self.clone();
        f.quote_mode = mode;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_record_separator_char(&self, sep: char) -> Self {
        let s = sep.to_string();
        let mut f = self.clone();
        f.record_separator = Some(s);
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_record_separator_str(&self, sep: Option<&str>) -> Self {
        let mut f = self.clone();
        f.record_separator = sep.map(|s| s.to_string());
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_skip_header_record(&self, skip: bool) -> Self {
        let mut f = self.clone();
        f.skip_header_record = skip;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_trailing_delimiter(&self, trailing: bool) -> Self {
        let mut f = self.clone();
        f.trailing_delimiter = trailing;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    pub fn with_trim(&self, trim: bool) -> Self {
        let mut f = self.clone();
        f.trim = trim;
        f.validate().expect("CSVFormat validation failed");
        f
    }

    /// Returns a [`Builder`] initialized from this format.
    pub fn builder(&self) -> Builder {
        Builder {
            delimiter: self.delimiter,
            quote_character: self.quote_character,
            quote_mode: self.quote_mode,
            comment_marker: self.comment_marker,
            escape_character: self.escape_character,
            ignore_surrounding_spaces: self.ignore_surrounding_spaces,
            ignore_empty_lines: self.ignore_empty_lines,
            record_separator: self.record_separator.clone(),
            null_string: self.null_string.clone(),
            header_comments: self.header_comments.clone(),
            header: self.header.clone(),
            skip_header_record: self.skip_header_record,
            allow_missing_column_names: self.allow_missing_column_names,
            ignore_header_case: self.ignore_header_case,
            trim: self.trim,
            trailing_delimiter: self.trailing_delimiter,
            auto_flush: self.auto_flush,
            mutable_records: self.mutable_records,
        }
    }
}

impl std::fmt::Display for CsvFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Delimiter=<{}>", self.delimiter)?;
        if let Some(e) = self.escape_character {
            write!(f, " Escape=<{}>", e)?;
        }
        if let Some(q) = self.quote_character {
            write!(f, " QuoteChar=<{}>", q)?;
        }
        if let Some(c) = self.comment_marker {
            write!(f, " CommentStart=<{}>", c)?;
        }
        if let Some(ref n) = self.null_string {
            write!(f, " NullString=<{}>", n)?;
        }
        if let Some(ref rs) = self.record_separator {
            write!(f, " RecordSeparator=<{}>", rs)?;
        }
        if self.ignore_empty_lines {
            write!(f, " EmptyLines:ignored")?;
        }
        if self.ignore_surrounding_spaces {
            write!(f, " SurroundingSpaces:ignored")?;
        }
        if self.ignore_header_case {
            write!(f, " IgnoreHeaderCase:ignored")?;
        }
        write!(f, " SkipHeaderRecord:{}", self.skip_header_record)?;
        if let Some(ref hc) = self.header_comments {
            write!(f, " HeaderComments:{:?}", hc)?;
        }
        if let Some(ref h) = self.header {
            write!(f, " Header:{:?}", h)?;
        }
        Ok(())
    }
}

/// Fluent builder for [`CsvFormat`].
#[derive(Debug, Clone)]
pub struct Builder {
    delimiter: char,
    quote_character: Option<char>,
    quote_mode: Option<QuoteMode>,
    comment_marker: Option<char>,
    escape_character: Option<char>,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    record_separator: Option<String>,
    null_string: Option<String>,
    header_comments: Option<Vec<String>>,
    header: Option<Vec<String>>,
    skip_header_record: bool,
    allow_missing_column_names: bool,
    ignore_header_case: bool,
    trim: bool,
    trailing_delimiter: bool,
    auto_flush: bool,
    mutable_records: bool,
}

impl Builder {
    /// Creates a new Builder with only the delimiter; all other fields default to None/false.
    pub fn new(delimiter: char) -> Self {
        Builder {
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

    pub fn set_delimiter(mut self, delimiter: char) -> Self {
        self.delimiter = delimiter;
        self
    }

    pub fn set_quote(mut self, quote: Option<char>) -> Self {
        self.quote_character = quote;
        self
    }

    pub fn set_quote_mode(mut self, mode: Option<QuoteMode>) -> Self {
        self.quote_mode = mode;
        self
    }

    pub fn set_comment_marker(mut self, marker: Option<char>) -> Self {
        self.comment_marker = marker;
        self
    }

    pub fn set_escape(mut self, escape: Option<char>) -> Self {
        self.escape_character = escape;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.ignore_surrounding_spaces = v;
        self
    }

    pub fn set_ignore_empty_lines(mut self, v: bool) -> Self {
        self.ignore_empty_lines = v;
        self
    }

    pub fn set_record_separator(mut self, sep: Option<String>) -> Self {
        self.record_separator = sep;
        self
    }

    pub fn set_null_string(mut self, s: Option<String>) -> Self {
        self.null_string = s;
        self
    }

    pub fn set_header_comments(mut self, comments: Option<Vec<String>>) -> Self {
        self.header_comments = comments;
        self
    }

    pub fn set_header(mut self, header: Option<Vec<String>>) -> Self {
        self.header = header;
        self
    }

    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.skip_header_record = v;
        self
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v;
        self
    }

    pub fn set_ignore_header_case(mut self, v: bool) -> Self {
        self.ignore_header_case = v;
        self
    }

    pub fn set_trim(mut self, v: bool) -> Self {
        self.trim = v;
        self
    }

    pub fn set_trailing_delimiter(mut self, v: bool) -> Self {
        self.trailing_delimiter = v;
        self
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.auto_flush = v;
        self
    }

    pub fn set_mutable_records(mut self, v: bool) -> Self {
        self.mutable_records = v;
        self
    }

    /// Consumes the builder and produces a validated [`CsvFormat`].
    pub fn build(self) -> CsvFormat {
        CsvFormat::new(
            self.delimiter,
            self.quote_character,
            self.quote_mode,
            self.comment_marker,
            self.escape_character,
            self.ignore_surrounding_spaces,
            self.ignore_empty_lines,
            self.record_separator.as_deref(),
            self.null_string.as_deref(),
            self.header_comments,
            self.header,
            self.skip_header_record,
            self.allow_missing_column_names,
            self.ignore_header_case,
            self.trim,
            self.trailing_delimiter,
            self.auto_flush,
            self.mutable_records,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quote_mode::QuoteMode;

    // ---- DEFAULT format ----

    #[test]
    fn test_default_delimiter() {
        assert_eq!(CsvFormat::default_format().delimiter, ',');
    }

    #[test]
    fn test_default_quote_char() {
        assert_eq!(CsvFormat::default_format().quote_character, Some('"'));
    }

    #[test]
    fn test_default_record_separator() {
        assert_eq!(
            CsvFormat::default_format().record_separator.as_deref(),
            Some("\r\n")
        );
    }

    #[test]
    fn test_default_ignore_empty_lines() {
        assert!(CsvFormat::default_format().ignore_empty_lines);
    }

    #[test]
    fn test_default_no_escape() {
        assert!(CsvFormat::default_format().escape_character.is_none());
    }

    #[test]
    fn test_default_no_comment_marker() {
        assert!(CsvFormat::default_format().comment_marker.is_none());
    }

    #[test]
    fn test_default_no_null_string() {
        assert!(CsvFormat::default_format().null_string.is_none());
    }

    #[test]
    fn test_default_no_quote_mode() {
        assert!(CsvFormat::default_format().quote_mode.is_none());
    }

    // ---- RFC4180 format ----

    #[test]
    fn test_rfc4180_delimiter() {
        assert_eq!(CsvFormat::rfc4180().delimiter, ',');
    }

    #[test]
    fn test_rfc4180_ignore_empty_lines_false() {
        assert!(!CsvFormat::rfc4180().ignore_empty_lines);
    }

    #[test]
    fn test_rfc4180_record_separator() {
        assert_eq!(CsvFormat::rfc4180().record_separator.as_deref(), Some("\r\n"));
    }

    // ---- EXCEL format ----

    #[test]
    fn test_excel_delimiter() {
        assert_eq!(CsvFormat::excel().delimiter, ',');
    }

    #[test]
    fn test_excel_ignore_empty_lines_false() {
        assert!(!CsvFormat::excel().ignore_empty_lines);
    }

    #[test]
    fn test_excel_allow_missing_column_names() {
        assert!(CsvFormat::excel().allow_missing_column_names);
    }

    #[test]
    fn test_excel_record_separator() {
        assert_eq!(CsvFormat::excel().record_separator.as_deref(), Some("\r\n"));
    }

    // ---- MYSQL format ----

    #[test]
    fn test_mysql_delimiter() {
        assert_eq!(CsvFormat::mysql().delimiter, '\t');
    }

    #[test]
    fn test_mysql_no_quote() {
        assert!(CsvFormat::mysql().quote_character.is_none());
    }

    #[test]
    fn test_mysql_escape() {
        assert_eq!(CsvFormat::mysql().escape_character, Some('\\'));
    }

    #[test]
    fn test_mysql_record_separator() {
        assert_eq!(CsvFormat::mysql().record_separator.as_deref(), Some("\n"));
    }

    #[test]
    fn test_mysql_null_string() {
        assert_eq!(CsvFormat::mysql().null_string.as_deref(), Some("\\N"));
    }

    #[test]
    fn test_mysql_quote_mode() {
        assert_eq!(CsvFormat::mysql().quote_mode, Some(QuoteMode::AllNonNull));
    }

    #[test]
    fn test_mysql_ignore_empty_lines_false() {
        assert!(!CsvFormat::mysql().ignore_empty_lines);
    }

    // ---- POSTGRESQL_CSV format ----

    #[test]
    fn test_postgresql_csv_delimiter() {
        assert_eq!(CsvFormat::postgresql_csv().delimiter, ',');
    }

    #[test]
    fn test_postgresql_csv_quote() {
        assert_eq!(CsvFormat::postgresql_csv().quote_character, Some('"'));
    }

    #[test]
    fn test_postgresql_csv_escape() {
        assert_eq!(CsvFormat::postgresql_csv().escape_character, Some('"'));
    }

    #[test]
    fn test_postgresql_csv_record_separator() {
        assert_eq!(
            CsvFormat::postgresql_csv().record_separator.as_deref(),
            Some("\n")
        );
    }

    #[test]
    fn test_postgresql_csv_null_string() {
        assert_eq!(CsvFormat::postgresql_csv().null_string.as_deref(), Some(""));
    }

    #[test]
    fn test_postgresql_csv_quote_mode() {
        assert_eq!(
            CsvFormat::postgresql_csv().quote_mode,
            Some(QuoteMode::AllNonNull)
        );
    }

    #[test]
    fn test_postgresql_csv_ignore_empty_lines_false() {
        assert!(!CsvFormat::postgresql_csv().ignore_empty_lines);
    }

    // ---- POSTGRESQL_TEXT format ----

    #[test]
    fn test_postgresql_text_delimiter() {
        assert_eq!(CsvFormat::postgresql_text().delimiter, '\t');
    }

    #[test]
    fn test_postgresql_text_null_string() {
        assert_eq!(
            CsvFormat::postgresql_text().null_string.as_deref(),
            Some("\\N")
        );
    }

    #[test]
    fn test_postgresql_text_escape() {
        assert_eq!(CsvFormat::postgresql_text().escape_character, Some('"'));
    }

    #[test]
    fn test_postgresql_text_record_separator() {
        assert_eq!(
            CsvFormat::postgresql_text().record_separator.as_deref(),
            Some("\n")
        );
    }

    #[test]
    fn test_postgresql_text_quote_mode() {
        assert_eq!(
            CsvFormat::postgresql_text().quote_mode,
            Some(QuoteMode::AllNonNull)
        );
    }

    // ---- INFORMIX_UNLOAD format ----

    #[test]
    fn test_informix_unload_delimiter() {
        assert_eq!(CsvFormat::informix_unload().delimiter, '|');
    }

    #[test]
    fn test_informix_unload_escape() {
        assert_eq!(CsvFormat::informix_unload().escape_character, Some('\\'));
    }

    #[test]
    fn test_informix_unload_quote() {
        assert_eq!(CsvFormat::informix_unload().quote_character, Some('"'));
    }

    #[test]
    fn test_informix_unload_record_separator() {
        assert_eq!(
            CsvFormat::informix_unload().record_separator.as_deref(),
            Some("\n")
        );
    }

    // ---- INFORMIX_UNLOAD_CSV format ----

    #[test]
    fn test_informix_unload_csv_delimiter() {
        assert_eq!(CsvFormat::informix_unload_csv().delimiter, ',');
    }

    #[test]
    fn test_informix_unload_csv_quote() {
        assert_eq!(CsvFormat::informix_unload_csv().quote_character, Some('"'));
    }

    #[test]
    fn test_informix_unload_csv_no_escape() {
        assert!(CsvFormat::informix_unload_csv().escape_character.is_none());
    }

    #[test]
    fn test_informix_unload_csv_record_separator() {
        assert_eq!(
            CsvFormat::informix_unload_csv().record_separator.as_deref(),
            Some("\n")
        );
    }

    // ---- TDF format ----

    #[test]
    fn test_tdf_delimiter() {
        assert_eq!(CsvFormat::tdf().delimiter, '\t');
    }

    #[test]
    fn test_tdf_quote() {
        assert_eq!(CsvFormat::tdf().quote_character, Some('"'));
    }

    #[test]
    fn test_tdf_record_separator() {
        assert_eq!(CsvFormat::tdf().record_separator.as_deref(), Some("\r\n"));
    }

    #[test]
    fn test_tdf_ignore_surrounding_spaces() {
        assert!(CsvFormat::tdf().ignore_surrounding_spaces);
    }

    // ---- Builder tests ----

    #[test]
    fn test_builder_from_default() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_delimiter(';')
            .build();
        assert_eq!(fmt.delimiter, ';');
        assert_eq!(fmt.quote_character, Some('"'));
    }

    #[test]
    fn test_builder_new() {
        let fmt = Builder::new(',')
            .set_quote(Some('"'))
            .set_ignore_empty_lines(true)
            .set_record_separator(Some("\r\n".to_string()))
            .build();
        assert_eq!(fmt.delimiter, ',');
        assert_eq!(fmt.quote_character, Some('"'));
        assert!(fmt.ignore_empty_lines);
        assert_eq!(fmt.record_separator.as_deref(), Some("\r\n"));
    }

    #[test]
    fn test_builder_all_fields() {
        let fmt = Builder::new('\t')
            .set_quote(None)
            .set_escape(Some('\\'))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .set_null_string(Some("\\N".to_string()))
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(false)
            .set_ignore_header_case(false)
            .set_trim(false)
            .set_trailing_delimiter(false)
            .set_auto_flush(false)
            .set_mutable_records(false)
            .build();
        assert_eq!(fmt.delimiter, '\t');
        assert!(fmt.quote_character.is_none());
        assert_eq!(fmt.escape_character, Some('\\'));
        assert_eq!(fmt.quote_mode, Some(QuoteMode::AllNonNull));
        assert_eq!(fmt.null_string.as_deref(), Some("\\N"));
    }

    // ---- Validation tests ----

    #[test]
    #[should_panic]
    fn test_validate_line_break_delimiter() {
        CsvFormat::new_format('\n');
    }

    #[test]
    #[should_panic]
    fn test_validate_quote_same_as_delimiter() {
        CsvFormat::default_format().with_quote(Some(','));
    }

    #[test]
    fn test_validate_none_mode_needs_escape() {
        // QuoteMode::None without escape should fail
        let result = CsvFormat::default_format()
            .with_escape(None)
            .with_quote(None); // first remove quote
        // Now try to set None quote mode without escape
        let fmt_no_escape = {
            let mut f = result.clone();
            f.escape_character = None;
            f.quote_mode = Some(QuoteMode::None);
            f.validate()
        };
        assert!(fmt_no_escape.is_err());
    }

    // ---- with_X method tests ----

    #[test]
    fn test_with_delimiter() {
        let fmt = CsvFormat::default_format().with_delimiter(';');
        assert_eq!(fmt.delimiter, ';');
    }

    #[test]
    fn test_with_quote() {
        let fmt = CsvFormat::default_format().with_quote(Some('\''));
        assert_eq!(fmt.quote_character, Some('\''));
    }

    #[test]
    fn test_with_escape() {
        let fmt = CsvFormat::default_format().with_escape(Some('\\'));
        assert_eq!(fmt.escape_character, Some('\\'));
    }

    #[test]
    fn test_with_null_string() {
        let fmt = CsvFormat::default_format().with_null_string(Some("NULL"));
        assert_eq!(fmt.null_string.as_deref(), Some("NULL"));
    }

    #[test]
    fn test_with_record_separator_char() {
        let fmt = CsvFormat::default_format().with_record_separator_char('\n');
        assert_eq!(fmt.record_separator.as_deref(), Some("\n"));
    }

    #[test]
    fn test_with_skip_header_record() {
        let fmt = CsvFormat::default_format().with_skip_header_record(true);
        assert!(fmt.skip_header_record);
    }

    #[test]
    fn test_with_trim() {
        let fmt = CsvFormat::default_format().with_trim(true);
        assert!(fmt.trim);
    }

    #[test]
    fn test_with_trailing_delimiter() {
        let fmt = CsvFormat::default_format().with_trailing_delimiter(true);
        assert!(fmt.trailing_delimiter);
    }

    #[test]
    fn test_with_auto_flush() {
        let fmt = CsvFormat::default_format().with_auto_flush(true);
        assert!(fmt.auto_flush);
    }

    #[test]
    fn test_with_mutable_records() {
        let fmt = CsvFormat::default_format().with_mutable_records(true);
        assert!(fmt.mutable_records);
    }

    #[test]
    fn test_with_comment_marker() {
        let fmt = CsvFormat::default_format().with_comment_marker(Some('#'));
        assert_eq!(fmt.comment_marker, Some('#'));
    }

    #[test]
    fn test_with_header() {
        let fmt = CsvFormat::default_format()
            .with_header(Some(vec!["a".to_string(), "b".to_string()]));
        assert_eq!(fmt.header.as_ref().unwrap().len(), 2);
    }

    #[test]
    fn test_with_header_comments() {
        let fmt = CsvFormat::default_format()
            .with_header_comments(Some(vec!["generated".to_string()]));
        assert_eq!(
            fmt.header_comments.as_ref().unwrap()[0],
            "generated"
        );
    }

    #[test]
    fn test_with_ignore_header_case() {
        let fmt = CsvFormat::default_format().with_ignore_header_case(true);
        assert!(fmt.ignore_header_case);
    }

    #[test]
    fn test_display() {
        let s = format!("{}", CsvFormat::default_format());
        assert!(s.contains("Delimiter=<,>"));
        assert!(s.contains("QuoteChar=<\">"));
    }

    #[test]
    fn test_new_format() {
        let fmt = CsvFormat::new_format(';');
        assert_eq!(fmt.delimiter, ';');
        assert!(fmt.quote_character.is_none());
    }

    #[test]
    fn test_is_quote_character_set() {
        assert!(CsvFormat::default_format().is_quote_character_set());
        assert!(!CsvFormat::mysql().is_quote_character_set());
    }

    #[test]
    fn test_is_escape_character_set() {
        assert!(!CsvFormat::default_format().is_escape_character_set());
        assert!(CsvFormat::mysql().is_escape_character_set());
    }

    #[test]
    fn test_is_null_string_set() {
        assert!(!CsvFormat::default_format().is_null_string_set());
        assert!(CsvFormat::mysql().is_null_string_set());
    }

    #[test]
    fn test_first_record_as_header() {
        let fmt = CsvFormat::default_format().with_first_record_as_header();
        assert!(fmt.skip_header_record);
        assert_eq!(fmt.header, Some(vec![]));
    }

    #[test]
    fn test_duplicate_header_validation() {
        let result = {
            let mut f = CsvFormat::default_format();
            f.header = Some(vec!["a".to_string(), "a".to_string()]);
            f.validate()
        };
        assert!(result.is_err());
    }
}
