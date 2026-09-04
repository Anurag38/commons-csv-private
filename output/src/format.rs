use std::collections::HashSet;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::io::Write;

use crate::constants::{
    BACKSLASH, COMMA, COMMENT, CR, CRLF, DOUBLE_QUOTE_CHAR, EMPTY, LF, PIPE, SP, TAB,
};
use crate::error::{CsvError, Result};
use crate::quote_mode::QuoteMode;

// ------------------------------------------------------------------
// Predefined enum
// ------------------------------------------------------------------

/// Named predefined formats, mirroring Java's `CSVFormat.Predefined`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Predefined {
    Default,
    Excel,
    InformixUnload,
    InformixUnloadCsv,
    MySQL,
    PostgreSQLCsv,
    PostgreSQLText,
    RFC4180,
    TDF,
}

impl Predefined {
    pub fn get_format(&self) -> CSVFormat {
        match self {
            Predefined::Default => CSVFormat::default_format(),
            Predefined::Excel => CSVFormat::excel(),
            Predefined::InformixUnload => CSVFormat::informix_unload(),
            Predefined::InformixUnloadCsv => CSVFormat::informix_unload_csv(),
            Predefined::MySQL => CSVFormat::mysql(),
            Predefined::PostgreSQLCsv => CSVFormat::postgresql_csv(),
            Predefined::PostgreSQLText => CSVFormat::postgresql_text(),
            Predefined::RFC4180 => CSVFormat::rfc4180(),
            Predefined::TDF => CSVFormat::tdf(),
        }
    }

    pub fn value_of(name: &str) -> Option<Predefined> {
        match name {
            "Default" => Some(Predefined::Default),
            "Excel" => Some(Predefined::Excel),
            "InformixUnload" => Some(Predefined::InformixUnload),
            "InformixUnloadCsv" => Some(Predefined::InformixUnloadCsv),
            "MySQL" => Some(Predefined::MySQL),
            "PostgreSQLCsv" => Some(Predefined::PostgreSQLCsv),
            "PostgreSQLText" => Some(Predefined::PostgreSQLText),
            "RFC4180" => Some(Predefined::RFC4180),
            "TDF" => Some(Predefined::TDF),
            _ => None,
        }
    }
}

// ------------------------------------------------------------------
// CSVFormat struct
// ------------------------------------------------------------------

/// Specifies the format of a CSV file and parses/prints CSV.
///
/// Mirrors Java's `org.apache.commons.csv.CSVFormat` (18 configuration fields).
#[derive(Debug, Clone)]
pub struct CSVFormat {
    pub(crate) delimiter: char,
    pub(crate) quote_character: Option<char>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) escape_character: Option<char>,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) record_separator: Option<String>,
    pub(crate) null_string: Option<String>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) header: Option<Vec<String>>,
    pub(crate) skip_header_record: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trim: bool,
    pub(crate) mutable_records: bool,
    pub(crate) auto_flush: bool,
}

impl CSVFormat {
    // ------------------------------------------------------------------
    // Internal constructor — validates immediately
    // ------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn new_internal(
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
    ) -> Self {
        let fmt = CSVFormat {
            delimiter,
            quote_character,
            quote_mode,
            comment_marker,
            escape_character,
            ignore_surrounding_spaces,
            allow_missing_column_names,
            ignore_empty_lines,
            record_separator,
            null_string,
            header_comments,
            header,
            skip_header_record,
            ignore_header_case,
            trailing_delimiter,
            trim,
            mutable_records,
            auto_flush,
        };
        fmt.validate_panic();
        fmt
    }

    fn validate_panic(&self) {
        if let Err(e) = self.validate() {
            panic!("{}", e);
        }
    }

    // ------------------------------------------------------------------
    // Predefined format constructors
    // ------------------------------------------------------------------

    /// Standard comma separated format (DEFAULT).
    /// delimiter=',', quote='"', recordSep="\r\n", ignoreEmptyLines=true
    pub fn default_format() -> Self {
        CSVFormat::new_internal(
            COMMA,
            Some(DOUBLE_QUOTE_CHAR),
            None,
            None,
            None,
            false,
            true,
            Some(CRLF.to_string()),
            None,
            None,
            None,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
        )
    }

    /// Excel format: DEFAULT + ignoreEmptyLines=false + allowMissingColumnNames=true
    pub fn excel() -> Self {
        CSVFormat::default_format()
            .with_ignore_empty_lines(false)
            .with_allow_missing_column_names(true)
    }

    /// INFORMIX_UNLOAD: delimiter='|', escape='\\', quote='"', recordSep="\n"
    pub fn informix_unload() -> Self {
        CSVFormat::default_format()
            .with_delimiter_unchecked(PIPE)
            .with_escape_unchecked(Some(BACKSLASH))
            .with_quote_unchecked(Some(DOUBLE_QUOTE_CHAR))
            .with_record_separator_str("\n")
    }

    /// INFORMIX_UNLOAD_CSV: delimiter=',', quote='"', recordSep="\n"
    pub fn informix_unload_csv() -> Self {
        CSVFormat::default_format()
            .with_delimiter_unchecked(COMMA)
            .with_quote_unchecked(Some(DOUBLE_QUOTE_CHAR))
            .with_record_separator_str("\n")
    }

    /// MySQL: delimiter='\t', escape='\\', ignoreEmptyLines=false, quote=null, recordSep="\n",
    ///        nullString="\\N", quoteMode=ALL_NON_NULL
    pub fn mysql() -> Self {
        CSVFormat::default_format()
            .with_delimiter_unchecked(TAB)
            .with_escape_unchecked(Some(BACKSLASH))
            .with_ignore_empty_lines(false)
            .with_quote_unchecked(None)
            .with_record_separator_str("\n")
            .with_null_string(Some("\\N".to_string()))
            .with_quote_mode_opt(Some(QuoteMode::ALL_NON_NULL))
    }

    /// PostgreSQL CSV: delimiter=',', escape='"', ignoreEmptyLines=false, quote='"',
    ///                 recordSep="\n", nullString="", quoteMode=ALL_NON_NULL
    pub fn postgresql_csv() -> Self {
        CSVFormat::default_format()
            .with_delimiter_unchecked(COMMA)
            .with_escape_unchecked(Some(DOUBLE_QUOTE_CHAR))
            .with_ignore_empty_lines(false)
            .with_quote_unchecked(Some(DOUBLE_QUOTE_CHAR))
            .with_record_separator_str("\n")
            .with_null_string(Some(EMPTY.to_string()))
            .with_quote_mode_opt(Some(QuoteMode::ALL_NON_NULL))
    }

    /// PostgreSQL Text: delimiter='\t', escape='"', ignoreEmptyLines=false, quote='"',
    ///                  recordSep="\n", nullString="\\N", quoteMode=ALL_NON_NULL
    pub fn postgresql_text() -> Self {
        CSVFormat::default_format()
            .with_delimiter_unchecked(TAB)
            .with_escape_unchecked(Some(DOUBLE_QUOTE_CHAR))
            .with_ignore_empty_lines(false)
            .with_quote_unchecked(Some(DOUBLE_QUOTE_CHAR))
            .with_record_separator_str("\n")
            .with_null_string(Some("\\N".to_string()))
            .with_quote_mode_opt(Some(QuoteMode::ALL_NON_NULL))
    }

    /// RFC 4180: DEFAULT + ignoreEmptyLines=false
    pub fn rfc4180() -> Self {
        CSVFormat::default_format().with_ignore_empty_lines(false)
    }

    /// TDF: DEFAULT + delimiter='\t' + ignoreSurroundingSpaces=true
    pub fn tdf() -> Self {
        CSVFormat::default_format()
            .with_delimiter_unchecked(TAB)
            .with_ignore_surrounding_spaces(true)
    }

    // Private unchecked builder helpers used to construct predefined formats
    // (they all come from valid bases, but re-validation still runs in new_internal)
    fn with_delimiter_unchecked(self, d: char) -> Self {
        self.with_delimiter(d).expect("valid delimiter in predefined format")
    }
    fn with_escape_unchecked(self, e: Option<char>) -> Self {
        self.with_escape(e).expect("valid escape in predefined format")
    }
    fn with_quote_unchecked(self, q: Option<char>) -> Self {
        self.with_quote(q).expect("valid quote in predefined format")
    }
    fn with_record_separator_str(self, s: &str) -> Self {
        self.with_record_separator_string(Some(s.to_string()))
    }
    fn with_quote_mode_opt(self, m: Option<QuoteMode>) -> Self {
        let mut f = self;
        f.quote_mode = m;
        f.validate_panic();
        f
    }

    // ------------------------------------------------------------------
    // Public factory methods
    // ------------------------------------------------------------------

    /// Creates a new format with only delimiter set; all other fields default/false/None.
    pub fn new_format(delimiter: char) -> Result<Self> {
        if is_line_break(delimiter) {
            return Err(CsvError::InvalidFormat(
                "The delimiter cannot be a line break".to_string(),
            ));
        }
        Ok(CSVFormat {
            delimiter,
            quote_character: None,
            quote_mode: None,
            comment_marker: None,
            escape_character: None,
            ignore_surrounding_spaces: false,
            allow_missing_column_names: false,
            ignore_empty_lines: false,
            record_separator: None,
            null_string: None,
            header_comments: None,
            header: None,
            skip_header_record: false,
            ignore_header_case: false,
            trailing_delimiter: false,
            trim: false,
            mutable_records: false,
            auto_flush: false,
        })
    }

    /// Gets a predefined format by its Predefined enum name.
    pub fn value_of(name: &str) -> Option<CSVFormat> {
        Predefined::value_of(name).map(|p| p.get_format())
    }

    // ------------------------------------------------------------------
    // Validation
    // ------------------------------------------------------------------

    pub fn validate(&self) -> Result<()> {
        if is_line_break(self.delimiter) {
            return Err(CsvError::InvalidFormat(
                "The delimiter cannot be a line break".to_string(),
            ));
        }
        if let Some(q) = self.quote_character {
            if q == self.delimiter {
                return Err(CsvError::InvalidFormat(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    q
                )));
            }
        }
        if let Some(e) = self.escape_character {
            if e == self.delimiter {
                return Err(CsvError::InvalidFormat(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    e
                )));
            }
        }
        if let Some(c) = self.comment_marker {
            if c == self.delimiter {
                return Err(CsvError::InvalidFormat(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    c
                )));
            }
        }
        if let (Some(q), Some(c)) = (self.quote_character, self.comment_marker) {
            if q == c {
                return Err(CsvError::InvalidFormat(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    c
                )));
            }
        }
        if let (Some(e), Some(c)) = (self.escape_character, self.comment_marker) {
            if e == c {
                return Err(CsvError::InvalidFormat(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    c
                )));
            }
        }
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::NONE) {
            return Err(CsvError::InvalidFormat(
                "No quotes mode set but no escape character is set".to_string(),
            ));
        }
        if let Some(ref header) = self.header {
            let mut seen = HashSet::new();
            for h in header {
                if !seen.insert(h.as_str()) {
                    let list: Vec<&str> = header.iter().map(|s| s.as_str()).collect();
                    return Err(CsvError::InvalidFormat(format!(
                        "The header contains a duplicate entry: '{}' in [{}]",
                        h,
                        list.join(", ")
                    )));
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // Getters
    // ------------------------------------------------------------------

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
    pub fn get_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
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
    pub fn get_header(&self) -> Option<Vec<String>> {
        self.header.clone()
    }
    pub fn get_header_comments(&self) -> Option<Vec<String>> {
        self.header_comments.clone()
    }
    pub fn get_skip_header_record(&self) -> bool {
        self.skip_header_record
    }
    pub fn get_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }
    pub fn get_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }
    pub fn get_trim(&self) -> bool {
        self.trim
    }
    pub fn get_mutable_records(&self) -> bool {
        self.mutable_records
    }
    pub fn get_auto_flush(&self) -> bool {
        self.auto_flush
    }

    // ------------------------------------------------------------------
    // is_*_set predicates
    // ------------------------------------------------------------------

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

    // ------------------------------------------------------------------
    // Builder methods (withX — each returns a new CSVFormat)
    // ------------------------------------------------------------------

    pub fn with_delimiter(self, delimiter: char) -> Result<Self> {
        if is_line_break(delimiter) {
            return Err(CsvError::InvalidFormat(
                "The delimiter cannot be a line break".to_string(),
            ));
        }
        let mut f = self;
        f.delimiter = delimiter;
        f.validate()?;
        Ok(f)
    }

    pub fn with_quote(self, quote: Option<char>) -> Result<Self> {
        if let Some(q) = quote {
            if is_line_break(q) {
                return Err(CsvError::InvalidFormat(
                    "The quoteChar cannot be a line break".to_string(),
                ));
            }
        }
        let mut f = self;
        f.quote_character = quote;
        f.validate()?;
        Ok(f)
    }

    pub fn with_quote_char(self, quote: char) -> Result<Self> {
        self.with_quote(Some(quote))
    }

    pub fn with_quote_mode(self, mode: QuoteMode) -> Self {
        let mut f = self;
        f.quote_mode = Some(mode);
        f.validate_panic();
        f
    }

    /// Set quote mode WITHOUT calling validate_panic — use for explicit validation.
    /// Returns `self` with the field set; caller is responsible for calling `validate()`.
    pub fn with_quote_mode_raw(self, mode: QuoteMode) -> Self {
        let mut f = self;
        f.quote_mode = Some(mode);
        f
    }

    pub fn with_comment_marker(self, marker: Option<char>) -> Result<Self> {
        if let Some(c) = marker {
            if is_line_break(c) {
                return Err(CsvError::InvalidFormat(
                    "The comment start marker character cannot be a line break".to_string(),
                ));
            }
        }
        let mut f = self;
        f.comment_marker = marker;
        f.validate()?;
        Ok(f)
    }

    pub fn with_escape(self, escape: Option<char>) -> Result<Self> {
        if let Some(e) = escape {
            if is_line_break(e) {
                return Err(CsvError::InvalidFormat(
                    "The escape character cannot be a line break".to_string(),
                ));
            }
        }
        let mut f = self;
        f.escape_character = escape;
        f.validate()?;
        Ok(f)
    }

    pub fn with_escape_char(self, escape: char) -> Result<Self> {
        self.with_escape(Some(escape))
    }

    pub fn with_ignore_surrounding_spaces(self, v: bool) -> Self {
        let mut f = self;
        f.ignore_surrounding_spaces = v;
        f
    }

    pub fn with_allow_missing_column_names(self, v: bool) -> Self {
        let mut f = self;
        f.allow_missing_column_names = v;
        f
    }

    pub fn with_ignore_empty_lines(self, v: bool) -> Self {
        let mut f = self;
        f.ignore_empty_lines = v;
        f
    }

    pub fn with_record_separator_string(self, sep: Option<String>) -> Self {
        let mut f = self;
        f.record_separator = sep;
        f
    }

    pub fn with_record_separator_char(self, c: char) -> Self {
        self.with_record_separator_string(Some(c.to_string()))
    }

    pub fn with_null_string(self, s: Option<String>) -> Self {
        let mut f = self;
        f.null_string = s;
        f
    }

    pub fn with_header_slice(self, header: &[&str]) -> Result<Self> {
        let v: Vec<String> = header.iter().map(|s| s.to_string()).collect();
        self.with_header_vec(Some(v))
    }

    pub fn with_header_vec(self, header: Option<Vec<String>>) -> Result<Self> {
        let mut f = self;
        f.header = header;
        f.validate()?;
        Ok(f)
    }

    /// Set header to empty (will be read from first record).
    pub fn with_header_auto(self) -> Self {
        let mut f = self;
        f.header = Some(Vec::new());
        f
    }

    pub fn with_header_comments_vec(self, comments: Option<Vec<String>>) -> Self {
        let mut f = self;
        f.header_comments = comments;
        f
    }

    pub fn with_skip_header_record(self, v: bool) -> Self {
        let mut f = self;
        f.skip_header_record = v;
        f
    }

    pub fn with_first_record_as_header(self) -> Self {
        self.with_header_auto().with_skip_header_record(true)
    }

    pub fn with_ignore_header_case(self, v: bool) -> Self {
        let mut f = self;
        f.ignore_header_case = v;
        f
    }

    pub fn with_trailing_delimiter(self, v: bool) -> Self {
        let mut f = self;
        f.trailing_delimiter = v;
        f
    }

    pub fn with_trim(self, v: bool) -> Self {
        let mut f = self;
        f.trim = v;
        f
    }

    pub fn with_mutable_records(self, v: bool) -> Self {
        let mut f = self;
        f.mutable_records = v;
        f
    }

    pub fn with_auto_flush(self, v: bool) -> Self {
        let mut f = self;
        f.auto_flush = v;
        f
    }

    pub fn with_system_record_separator(self) -> Self {
        let sep = std::env::var("LINE_SEPARATOR")
            .unwrap_or_else(|_| {
                if cfg!(windows) {
                    "\r\n".to_string()
                } else {
                    "\n".to_string()
                }
            });
        self.with_record_separator_string(Some(sep))
    }

    // ------------------------------------------------------------------
    // Printing engine
    // ------------------------------------------------------------------

    /// Format values into a CSV string (no trailing record separator).
    pub fn format(&self, values: &[&str]) -> String {
        let mut out = Vec::new();
        for (i, v) in values.iter().enumerate() {
            self.print_value_to(v, &mut out, i == 0);
        }
        if self.trailing_delimiter {
            out.push(self.delimiter as u8);
        }
        // trim trailing record separator (Java does out.toString().trim())
        String::from_utf8(out).unwrap_or_default().trim().to_string()
    }

    /// Print the `value` as the next field to `out`. `new_record` is true if this is the first field.
    pub fn print_value<W: Write>(&self, value: Option<&str>, out: &mut W, new_record: bool) -> std::io::Result<()> {
        // Resolve null
        let owned: String;
        let char_seq: &str = if let Some(v) = value {
            v
        } else {
            // null handling
            if self.null_string.is_none() {
                EMPTY
            } else if self.quote_mode == Some(QuoteMode::ALL) {
                owned = format!(
                    "{}{}{}",
                    self.quote_character.unwrap_or('"'),
                    self.null_string.as_deref().unwrap_or(""),
                    self.quote_character.unwrap_or('"')
                );
                &owned
            } else {
                self.null_string.as_deref().unwrap_or("")
            }
        };

        let char_seq: std::borrow::Cow<str> = if self.trim {
            std::borrow::Cow::Owned(char_seq.trim().to_string())
        } else {
            std::borrow::Cow::Borrowed(char_seq)
        };

        self.print_inner(value, &char_seq, 0, char_seq.len(), out, new_record)
    }

    fn print_inner<W: Write>(
        &self,
        object: Option<&str>,
        value: &str,
        offset: usize,
        len: usize,
        out: &mut W,
        new_record: bool,
    ) -> std::io::Result<()> {
        if !new_record {
            out.write_all(&[self.delimiter as u8])?;
        }
        if object.is_none() {
            out.write_all(value[offset..offset + len].as_bytes())?;
        } else if self.is_quote_character_set() {
            self.print_and_quote(object, value, offset, len, out, new_record)?;
        } else if self.is_escape_character_set() {
            self.print_and_escape(value, offset, len, out)?;
        } else {
            out.write_all(value[offset..offset + len].as_bytes())?;
        }
        Ok(())
    }

    fn print_and_escape<W: Write>(
        &self,
        value: &str,
        offset: usize,
        len: usize,
        out: &mut W,
    ) -> std::io::Result<()> {
        let chars: Vec<char> = value.chars().collect();
        let end = offset + len;
        let delim = self.delimiter;
        let escape = self.escape_character.unwrap();

        let mut start = offset;
        let mut pos = offset;

        while pos < end {
            let c = chars[pos];
            if c == CR || c == LF || c == delim || c == escape {
                // write segment up until here
                if pos > start {
                    let s: String = chars[start..pos].iter().collect();
                    out.write_all(s.as_bytes())?;
                }
                let c2 = if c == LF { 'n' } else if c == CR { 'r' } else { c };
                let mut buf = [0u8; 4];
                let esc_bytes = escape.encode_utf8(&mut buf);
                out.write_all(esc_bytes.as_bytes())?;
                let mut buf2 = [0u8; 4];
                let c2_bytes = c2.encode_utf8(&mut buf2);
                out.write_all(c2_bytes.as_bytes())?;
                start = pos + 1;
            }
            pos += 1;
        }
        if pos > start {
            let s: String = chars[start..pos].iter().collect();
            out.write_all(s.as_bytes())?;
        }
        Ok(())
    }

    fn print_and_quote<W: Write>(
        &self,
        object: Option<&str>,
        value: &str,
        offset: usize,
        len: usize,
        out: &mut W,
        new_record: bool,
    ) -> std::io::Result<()> {
        let chars: Vec<char> = value.chars().collect();
        let end = offset + len;
        let delim_char = self.delimiter;
        let quote_char = self.quote_character.unwrap();

        let quote_mode_policy = self.quote_mode.unwrap_or(QuoteMode::MINIMAL);

        let mut quote = false;
        let mut start = offset;
        let mut pos = offset;

        match quote_mode_policy {
            QuoteMode::ALL | QuoteMode::ALL_NON_NULL => {
                quote = true;
            }
            QuoteMode::NON_NUMERIC => {
                // Java: quote = !(object instanceof Number).
                // In this Rust port all values arrive as &str (never as a numeric type),
                // so we always quote — mirroring the Java behaviour when printing strings.
                quote = true;
            }
            QuoteMode::NONE => {
                self.print_and_escape(value, offset, len, out)?;
                return Ok(());
            }
            QuoteMode::MINIMAL => {
                if len == 0 {
                    if new_record {
                        quote = true;
                    }
                } else {
                    let c = chars[pos];
                    if (c as u32) <= (COMMENT as u32) {
                        quote = true;
                    } else {
                        while pos < end {
                            let c2 = chars[pos];
                            if c2 == LF || c2 == CR || c2 == quote_char || c2 == delim_char {
                                quote = true;
                                break;
                            }
                            pos += 1;
                        }
                        if !quote {
                            pos = end - 1;
                            let c_last = chars[pos];
                            if (c_last as u32) <= (SP as u32) {
                                quote = true;
                            }
                        }
                    }
                }
                if !quote {
                    let s: String = chars[start..end].iter().collect();
                    out.write_all(s.as_bytes())?;
                    return Ok(());
                }
            }
        }

        if !quote {
            let s: String = chars[start..end].iter().collect();
            out.write_all(s.as_bytes())?;
            return Ok(());
        }

        // write opening quote
        let mut qbuf = [0u8; 4];
        out.write_all(quote_char.encode_utf8(&mut qbuf).as_bytes())?;

        // reset pos to offset for scanning
        pos = offset;
        start = offset;
        while pos < end {
            let c = chars[pos];
            if c == quote_char {
                // write chunk up to and including this quote (doubling it)
                let s: String = chars[start..pos + 1].iter().collect();
                out.write_all(s.as_bytes())?;
                start = pos; // will write quote again on next iteration start
            }
            pos += 1;
        }
        // write last segment
        let s: String = chars[start..pos].iter().collect();
        out.write_all(s.as_bytes())?;

        // write closing quote
        out.write_all(quote_char.encode_utf8(&mut qbuf).as_bytes())?;
        Ok(())
    }

    /// Lower-level print used by CSVPrinter; value is always a &str (not null).
    pub fn print_str<W: Write>(&self, value: &str, out: &mut W, new_record: bool) -> std::io::Result<()> {
        self.print_value(Some(value), out, new_record)
    }

    /// Outputs trailing delimiter (if set) and record separator (if set).
    pub fn println<W: Write>(&self, out: &mut W) -> std::io::Result<()> {
        if self.trailing_delimiter {
            out.write_all(&[self.delimiter as u8])?;
        }
        if let Some(ref sep) = self.record_separator {
            out.write_all(sep.as_bytes())?;
        }
        Ok(())
    }

    /// Prints values as a single record followed by the record separator.
    pub fn print_record<W: Write>(&self, out: &mut W, values: &[&str]) -> std::io::Result<()> {
        for (i, v) in values.iter().enumerate() {
            self.print_str(v, out, i == 0)?;
        }
        self.println(out)?;
        Ok(())
    }

    /// Helper used internally by print_value for null-aware printing.
    fn print_value_to(&self, value: &str, out: &mut Vec<u8>, new_record: bool) {
        self.print_str(value, out, new_record).ok();
    }
}

// ------------------------------------------------------------------
// PartialEq / Hash (reference subset — NO ignore_header_case in Hash)
// ------------------------------------------------------------------

impl PartialEq for CSVFormat {
    fn eq(&self, other: &Self) -> bool {
        self.delimiter == other.delimiter
            && self.quote_mode == other.quote_mode
            && self.quote_character == other.quote_character
            && self.comment_marker == other.comment_marker
            && self.escape_character == other.escape_character
            && self.null_string == other.null_string
            && self.header == other.header
            && self.ignore_surrounding_spaces == other.ignore_surrounding_spaces
            && self.ignore_empty_lines == other.ignore_empty_lines
            && self.skip_header_record == other.skip_header_record
            && self.record_separator == other.record_separator
    }
}

impl Eq for CSVFormat {}

impl Hash for CSVFormat {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.delimiter.hash(state);
        self.quote_mode.hash(state);
        self.quote_character.hash(state);
        self.comment_marker.hash(state);
        self.escape_character.hash(state);
        self.null_string.hash(state);
        self.header.hash(state);
        self.ignore_surrounding_spaces.hash(state);
        self.ignore_empty_lines.hash(state);
        self.skip_header_record.hash(state);
        self.record_separator.hash(state);
        // NOTE: ignore_header_case intentionally excluded to match PartialEq subset
    }
}

// ------------------------------------------------------------------
// Display (to_string)
// ------------------------------------------------------------------

impl fmt::Display for CSVFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Delimiter=<{}>", self.delimiter)?;
        if self.is_escape_character_set() {
            write!(f, " Escape=<{}>", self.escape_character.unwrap())?;
        }
        if self.is_quote_character_set() {
            write!(f, " QuoteChar=<{}>", self.quote_character.unwrap())?;
        }
        if self.is_comment_marker_set() {
            write!(f, " CommentStart=<{}>", self.comment_marker.unwrap())?;
        }
        if self.is_null_string_set() {
            write!(f, " NullString=<{}>", self.null_string.as_deref().unwrap())?;
        }
        if let Some(ref sep) = self.record_separator {
            write!(f, " RecordSeparator=<{}>", sep)?;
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

// ------------------------------------------------------------------
// Helpers
// ------------------------------------------------------------------

fn is_line_break(c: char) -> bool {
    c == LF || c == CR
}

/// Check if a string is numeric (integer or floating point, optionally signed).
fn is_numeric_str(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    s.parse::<i64>().is_ok() || s.parse::<f64>().is_ok()
}
