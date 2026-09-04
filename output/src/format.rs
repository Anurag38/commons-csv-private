use std::hash::{Hash, Hasher};
use std::io::Write;
use crate::constants::*;
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;

/// Specifies the format of a CSV file.
#[derive(Debug, Clone)]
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

/// Java CSVFormat.equals() only compares these 11 fields (excludes allowMissingColumnNames,
/// ignoreHeaderCase, trim, trailingDelimiter, autoFlush, mutableRecords, headerComments).
impl PartialEq for CSVFormat {
    fn eq(&self, other: &Self) -> bool {
        self.delimiter == other.delimiter
            && self.quote_mode == other.quote_mode
            && self.quote_char == other.quote_char
            && self.comment_marker == other.comment_marker
            && self.escape_char == other.escape_char
            && self.null_string == other.null_string
            && self.header == other.header
            && self.ignore_surrounding_spaces == other.ignore_surrounding_spaces
            && self.ignore_empty_lines == other.ignore_empty_lines
            && self.skip_header_record == other.skip_header_record
            && self.record_separator == other.record_separator
    }
}

impl Eq for CSVFormat {}

/// Java CSVFormat.hashCode() includes: delimiter, quoteMode, quoteCharacter, commentMarker,
/// escapeCharacter, nullString, ignoreSurroundingSpaces, ignoreHeaderCase, ignoreEmptyLines,
/// skipHeaderRecord, recordSeparator, header.
impl Hash for CSVFormat {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.delimiter.hash(state);
        self.quote_mode.hash(state);
        self.quote_char.hash(state);
        self.comment_marker.hash(state);
        self.escape_char.hash(state);
        self.null_string.hash(state);
        self.ignore_surrounding_spaces.hash(state);
        self.ignore_header_case.hash(state);
        self.ignore_empty_lines.hash(state);
        self.skip_header_record.hash(state);
        self.record_separator.hash(state);
        self.header.hash(state);
    }
}

fn is_line_break(c: char) -> bool {
    c == CR || c == LF
}

fn is_line_break_opt(c: Option<char>) -> bool {
    c.map(is_line_break).unwrap_or(false)
}

impl CSVFormat {
    // ---- predefined formats ----

    /// Standard comma separated format.
    /// delimiter=',', quote='"', recordSeparator="\r\n", ignoreEmptyLines=true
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

    /// Excel format: DEFAULT + ignoreEmptyLines=false, allowMissingColumnNames=true
    pub fn excel() -> Self {
        Self::default_format()
            .with_ignore_empty_lines(false)
            .with_allow_missing_column_names(true)
    }

    /// RFC4180: DEFAULT + ignoreEmptyLines=false
    pub fn rfc4180() -> Self {
        Self::default_format().with_ignore_empty_lines(false)
    }

    /// MySQL: tab-delimited, no quote, escape='\', LF, nullString="\\N", quoteMode=ALL_NON_NULL
    pub fn mysql() -> Self {
        Self::default_format()
            .with_delimiter(TAB)
            .with_escape(BACKSLASH)
            .with_ignore_empty_lines(false)
            .with_quote_opt(None)
            .with_record_separator_str("\n")
            .with_null_string("\\N")
            .with_quote_mode(QuoteMode::AllNonNull)
    }

    /// TDF: tab-delimited, ignoreSurroundingSpaces=true
    pub fn tdf() -> Self {
        Self::default_format()
            .with_delimiter(TAB)
            .with_ignore_surrounding_spaces(true)
    }

    /// PostgreSQL CSV: comma, quote='"', escape='"', LF, nullString="", quoteMode=ALL_NON_NULL
    pub fn postgresql_csv() -> Self {
        Self::default_format()
            .with_delimiter(COMMA)
            .with_escape(DOUBLE_QUOTE_CHAR)
            .with_ignore_empty_lines(false)
            .with_quote(DOUBLE_QUOTE_CHAR)
            .with_record_separator_char(LF)
            .with_null_string("")
            .with_quote_mode(QuoteMode::AllNonNull)
    }

    /// PostgreSQL text: tab, quote='"', escape='"', LF, nullString="\\N", quoteMode=ALL_NON_NULL
    pub fn postgresql_text() -> Self {
        Self::default_format()
            .with_delimiter(TAB)
            .with_escape(DOUBLE_QUOTE_CHAR)
            .with_ignore_empty_lines(false)
            .with_quote(DOUBLE_QUOTE_CHAR)
            .with_record_separator_char(LF)
            .with_null_string("\\N")
            .with_quote_mode(QuoteMode::AllNonNull)
    }

    /// Informix UNLOAD: pipe, quote='"', escape='\', LF
    pub fn informix_unload() -> Self {
        Self::default_format()
            .with_delimiter(PIPE)
            .with_escape(BACKSLASH)
            .with_quote(DOUBLE_QUOTE_CHAR)
            .with_record_separator_char(LF)
    }

    /// Informix UNLOAD CSV: comma, quote='"', LF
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

    // ---- internal helpers ----

    /// Trim a string slice (chars <= SP from both ends).
    fn trim_value<'a>(&self, value: &'a str) -> &'a str {
        let s = value.trim_start_matches(|c: char| c <= SP);
        let s = s.trim_end_matches(|c: char| c <= SP);
        s
    }

    /// Core print dispatch: writes delimiter if !new_record, then the value.
    /// `object_is_null` - whether the original object was null
    /// `object_is_number` - whether original object is numeric (for NON_NUMERIC mode)
    pub(crate) fn print_value<W: Write>(
        &self,
        value: &str,
        out: &mut W,
        new_record: bool,
        object_is_null: bool,
        object_is_number: bool,
    ) -> Result<(), CsvError> {
        let value = if self.trim { self.trim_value(value) } else { value };
        if !new_record {
            write!(out, "{}", self.delimiter)?;
        }
        if object_is_null {
            // Java pre-quotes null as quoteChar+nullString+quoteChar when quoteMode==ALL
            if self.quote_mode == Some(QuoteMode::All) {
                if let Some(qc) = self.quote_char {
                    write!(out, "{}{}{}", qc, value, qc)?;
                } else {
                    write!(out, "{}", value)?;
                }
            } else {
                write!(out, "{}", value)?;
            }
        } else if self.is_quote_character_set() {
            self.print_and_quote_inner(value, out, new_record, object_is_number)?;
        } else if self.is_escape_character_set() {
            self.print_and_escape(value, out)?;
        } else {
            write!(out, "{}", value)?;
        }
        Ok(())
    }

    /// Format values into a string using this format.
    pub fn format(&self, values: &[Option<&str>]) -> Result<String, CsvError> {
        let mut buf: Vec<u8> = Vec::new();
        for (i, v) in values.iter().enumerate() {
            match v {
                None => {
                    // null value
                    let null_str = self.null_string.as_deref().unwrap_or("");
                    self.print_value(null_str, &mut buf, i == 0, true, false)?;
                }
                Some(s) => {
                    self.print_value(s, &mut buf, i == 0, false, false)?;
                }
            }
        }
        Ok(String::from_utf8(buf).map_err(|e| CsvError::InvalidFormat(e.to_string()))?)
    }

    /// Print and escape a value (used when escape is set but no quoting).
    pub fn print_and_escape<W: Write>(&self, value: &str, out: &mut W) -> Result<(), CsvError> {
        let escape = match self.escape_char {
            Some(e) => e,
            None => return Err(CsvError::IllegalState("escape not set".to_string())),
        };
        let delim = self.delimiter;
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();
        let mut start = 0usize;
        let mut pos = 0usize;

        while pos < len {
            let c = chars[pos];
            if c == CR || c == LF || c == delim || c == escape {
                // write segment up to this char
                if pos > start {
                    let s: String = chars[start..pos].iter().collect();
                    write!(out, "{}", s)?;
                }
                let escaped = if c == LF { 'n' } else if c == CR { 'r' } else { c };
                write!(out, "{}{}", escape, escaped)?;
                start = pos + 1;
            }
            pos += 1;
        }
        if pos > start {
            let s: String = chars[start..pos].iter().collect();
            write!(out, "{}", s)?;
        }
        Ok(())
    }

    /// Print a value with quoting according to quote mode.
    pub fn print_and_quote<W: Write>(&self, value: &str, out: &mut W, new_record: bool) -> Result<(), CsvError> {
        self.print_and_quote_inner(value, out, new_record, false)
    }

    fn print_and_quote_inner<W: Write>(
        &self,
        value: &str,
        out: &mut W,
        new_record: bool,
        is_number: bool,
    ) -> Result<(), CsvError> {
        let quote_char = match self.quote_char {
            Some(q) => q,
            None => return Err(CsvError::IllegalState("quote not set".to_string())),
        };
        let delim = self.delimiter;

        let quote_mode = self.quote_mode.unwrap_or(QuoteMode::Minimal);

        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();

        let quote: bool;

        match quote_mode {
            QuoteMode::All | QuoteMode::AllNonNull => {
                quote = true;
            }
            QuoteMode::NonNumeric => {
                quote = !is_number;
            }
            QuoteMode::None => {
                // Use escape-based output
                return self.print_and_escape(value, out);
            }
            QuoteMode::Minimal => {
                if len == 0 {
                    // always quote empty token if it's the first on the line
                    if new_record {
                        // write quoted empty
                        write!(out, "{}{}", quote_char, quote_char)?;
                    }
                    // else nothing to write (empty non-first field)
                    return Ok(());
                }
                // Check first char
                let first = chars[0];
                if (first as u32) <= (COMMENT as u32) {
                    // leading char <= '#' -> quote
                    return self.write_quoted(&chars, out, quote_char);
                }
                // scan for special chars
                let mut needs_quote = false;
                for &c in &chars {
                    if c == LF || c == CR || c == quote_char || c == delim {
                        needs_quote = true;
                        break;
                    }
                }
                if !needs_quote {
                    // check trailing char
                    let last = chars[len - 1];
                    if (last as u32) <= (SP as u32) {
                        needs_quote = true;
                    }
                }
                if !needs_quote {
                    write!(out, "{}", value)?;
                    return Ok(());
                }
                return self.write_quoted(&chars, out, quote_char);
            }
        }

        if !quote {
            write!(out, "{}", value)?;
            return Ok(());
        }

        self.write_quoted(&chars, out, quote_char)
    }

    /// Write a value surrounded by quote_char, doubling any embedded quotes.
    fn write_quoted<W: Write>(&self, chars: &[char], out: &mut W, quote_char: char) -> Result<(), CsvError> {
        write!(out, "{}", quote_char)?;
        let mut start = 0usize;
        let mut pos = 0usize;
        while pos < chars.len() {
            let c = chars[pos];
            if c == quote_char {
                // write up to and including this quote char (pos+1), then restart at pos (to double it)
                let seg: String = chars[start..pos + 1].iter().collect();
                write!(out, "{}", seg)?;
                start = pos; // start at quote_char again -> effectively doubles it
            }
            pos += 1;
        }
        // write last segment
        let seg: String = chars[start..pos].iter().collect();
        write!(out, "{}", seg)?;
        write!(out, "{}", quote_char)?;
        Ok(())
    }

    /// Print a newline record separator.
    pub fn println<W: Write>(&self, out: &mut W) -> Result<(), CsvError> {
        if self.trailing_delimiter {
            write!(out, "{}", self.delimiter)?;
        }
        if let Some(sep) = &self.record_separator {
            write!(out, "{}", sep)?;
        }
        Ok(())
    }

    /// Print a single record (values followed by record separator).
    pub fn print_record<W: Write>(&self, out: &mut W, values: &[Option<&str>]) -> Result<(), CsvError> {
        for (i, v) in values.iter().enumerate() {
            match v {
                None => {
                    let null_str = self.null_string.as_deref().unwrap_or("");
                    self.print_value(null_str, out, i == 0, true, false)?;
                }
                Some(s) => {
                    self.print_value(s, out, i == 0, false, false)?;
                }
            }
        }
        self.println(out)?;
        Ok(())
    }

    /// Validate the format configuration.
    pub fn validate(&self) -> Result<(), CsvError> {
        if is_line_break(self.delimiter) {
            return Err(CsvError::IllegalArgument("The delimiter cannot be a line break".to_string()));
        }

        if let Some(q) = self.quote_char {
            if q == self.delimiter {
                return Err(CsvError::IllegalArgument(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')", q
                )));
            }
        }

        if let Some(e) = self.escape_char {
            if e == self.delimiter {
                return Err(CsvError::IllegalArgument(format!(
                    "The escape character and the delimiter cannot be the same ('{}')", e
                )));
            }
        }

        if let Some(c) = self.comment_marker {
            if c == self.delimiter {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')", c
                )));
            }
        }

        if let (Some(q), Some(c)) = (self.quote_char, self.comment_marker) {
            if q == c {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')", c
                )));
            }
        }

        if let (Some(e), Some(c)) = (self.escape_char, self.comment_marker) {
            if e == c {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start and the escape character cannot be the same ('{}')", c
                )));
            }
        }

        if self.escape_char.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err(CsvError::IllegalArgument(
                "No quotes mode set but no escape character is set".to_string()
            ));
        }

        // validate header - no duplicates
        if let Some(headers) = &self.header {
            let mut seen = std::collections::HashSet::new();
            for h in headers {
                if !seen.insert(h.as_str()) {
                    return Err(CsvError::IllegalArgument(format!(
                        "The header contains a duplicate entry: '{}' in {:?}", h, headers
                    )));
                }
            }
        }

        Ok(())
    }
}
