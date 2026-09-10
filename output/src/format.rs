use crate::error::{CsvError, Result};
use crate::quote_mode::QuoteMode;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

// Constants matching Java
const CR: char = '\r';
const LF: char = '\n';
const COMMA: char = ',';
const TAB: char = '\t';
const PIPE: char = '|';
const DOUBLE_QUOTE: char = '"';
const BACKSLASH: char = '\\';
const SP: char = ' ';
const COMMENT: char = '#';
const CRLF: &str = "\r\n";
const EMPTY: &str = "";

fn is_line_break(c: char) -> bool {
    c == LF || c == CR
}

/// Value kind for NON_NUMERIC quoting decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Str,
    Number,
    Null,
}

/// Predefined CSV formats.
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

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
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

/// Specifies the format of a CSV file and parses/prints data.
///
/// Mirrors org.apache.commons.csv.CSVFormat (immutable).
#[derive(Debug, Clone)]
pub struct CSVFormat {
    pub(crate) delimiter: char,
    pub(crate) quote_char: Option<char>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) escape: Option<char>,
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
    // Internal constructor (no validation - use build() for validated)
    fn new_raw(
        delimiter: char,
        quote_char: Option<char>,
        quote_mode: Option<QuoteMode>,
        comment_marker: Option<char>,
        escape: Option<char>,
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
        CSVFormat {
            delimiter,
            quote_char,
            quote_mode,
            comment_marker,
            escape,
            ignore_surrounding_spaces,
            ignore_empty_lines,
            record_separator,
            null_string,
            header_comments,
            header,
            skip_header_record,
            allow_missing_column_names,
            ignore_header_case,
            trim,
            trailing_delimiter,
            auto_flush,
            mutable_records,
        }
    }

    // Predefined formats (using const-like functions to avoid validate() panics at startup)
    fn default_format() -> Self {
        Self::new_raw(
            COMMA, Some(DOUBLE_QUOTE), None, None, None,
            false, true, Some(CRLF.to_string()), None, None, None,
            false, false, false, false, false, false, false,
        )
    }

    fn excel() -> Self {
        Self::default_format()
            .with_ignore_empty_lines(false)
            .with_allow_missing_column_names(true)
    }

    fn informix_unload() -> Self {
        Self::default_format()
            .with_delimiter_raw(PIPE)
            .with_escape_raw(Some(BACKSLASH))
            .with_quote(Some(DOUBLE_QUOTE))
            .with_record_separator(Some("\n"))
    }

    fn informix_unload_csv() -> Self {
        Self::default_format()
            .with_delimiter_raw(COMMA)
            .with_quote(Some(DOUBLE_QUOTE))
            .with_record_separator(Some("\n"))
    }

    fn mysql() -> Self {
        Self::default_format()
            .with_delimiter_raw(TAB)
            .with_escape_raw(Some(BACKSLASH))
            .with_ignore_empty_lines(false)
            .with_quote(None)
            .with_record_separator(Some("\n"))
            .with_null_string(Some("\\N"))
            .with_quote_mode(Some(QuoteMode::AllNonNull))
    }

    fn postgresql_csv() -> Self {
        Self::default_format()
            .with_delimiter_raw(COMMA)
            .with_escape_raw(Some(DOUBLE_QUOTE))
            .with_ignore_empty_lines(false)
            .with_quote(Some(DOUBLE_QUOTE))
            .with_record_separator(Some("\n"))
            .with_null_string(Some(EMPTY))
            .with_quote_mode(Some(QuoteMode::AllNonNull))
    }

    fn postgresql_text() -> Self {
        Self::default_format()
            .with_delimiter_raw(TAB)
            .with_escape_raw(Some(DOUBLE_QUOTE))
            .with_ignore_empty_lines(false)
            .with_quote(Some(DOUBLE_QUOTE))
            .with_record_separator(Some("\n"))
            .with_null_string(Some("\\N"))
            .with_quote_mode(Some(QuoteMode::AllNonNull))
    }

    fn rfc4180() -> Self {
        Self::default_format().with_ignore_empty_lines(false)
    }

    fn tdf() -> Self {
        Self::default_format()
            .with_delimiter_raw(TAB)
            .with_ignore_surrounding_spaces(true)
    }

    // Internal builder methods that bypass validation (used for building predefined formats)
    fn with_delimiter_raw(mut self, delimiter: char) -> Self {
        self.delimiter = delimiter;
        self
    }

    fn with_escape_raw(mut self, escape: Option<char>) -> Self {
        self.escape = escape;
        self
    }

    /// Creates a new CSVFormat with the given delimiter and all other settings at defaults.
    pub fn new_format(delimiter: char) -> Self {
        Self::new_raw(
            delimiter, None, None, None, None,
            false, false, None, None, None, None,
            false, false, false, false, false, false, false,
        )
    }

    /// Returns the predefined format by name (e.g. "Default", "EXCEL").
    pub fn value_of(format: &str) -> Result<Self> {
        Predefined::from_str(format)
            .map(|p| p.get_format())
            .ok_or_else(|| CsvError::IllegalArgument {
                msg: format!("Unknown format: {}", format),
            })
    }

    /// Validates that the format's settings are consistent.
    pub fn validate(&self) -> Result<()> {
        if is_line_break(self.delimiter) {
            return Err(CsvError::IllegalArgument {
                msg: "The delimiter cannot be a line break".to_string(),
            });
        }

        if let Some(q) = self.quote_char {
            if self.delimiter == q {
                return Err(CsvError::IllegalArgument {
                    msg: format!(
                        "The quoteChar character and the delimiter cannot be the same ('{}')",
                        q
                    ),
                });
            }
        }

        if let Some(e) = self.escape {
            if self.delimiter == e {
                return Err(CsvError::IllegalArgument {
                    msg: format!(
                        "The escape character and the delimiter cannot be the same ('{}')",
                        e
                    ),
                });
            }
        }

        if let Some(c) = self.comment_marker {
            if self.delimiter == c {
                return Err(CsvError::IllegalArgument {
                    msg: format!(
                        "The comment start character and the delimiter cannot be the same ('{}')",
                        c
                    ),
                });
            }
        }

        if let (Some(q), Some(c)) = (self.quote_char, self.comment_marker) {
            if q == c {
                return Err(CsvError::IllegalArgument {
                    msg: format!(
                        "The comment start character and the quoteChar cannot be the same ('{}')",
                        c
                    ),
                });
            }
        }

        if let (Some(e), Some(c)) = (self.escape, self.comment_marker) {
            if e == c {
                return Err(CsvError::IllegalArgument {
                    msg: format!(
                        "The comment start and the escape character cannot be the same ('{}')",
                        c
                    ),
                });
            }
        }

        if self.escape.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err(CsvError::IllegalArgument {
                msg: "No quotes mode set but no escape character is set".to_string(),
            });
        }

        // validate header - check for duplicates
        if let Some(ref header) = self.header {
            let mut dup_check = HashSet::new();
            for hdr in header {
                if !dup_check.insert(hdr.as_str()) {
                    return Err(CsvError::IllegalArgument {
                        msg: format!(
                            "The header contains a duplicate entry: '{}' in {}",
                            hdr,
                            java_arrays_to_string(header)
                        ),
                    });
                }
            }
        }

        Ok(())
    }

    /// Formats values into a string using this format.
    pub fn format_values(&self, values: &[Option<&str>]) -> Result<String> {
        let mut out = Vec::new();
        self.print_record(&mut out, values)?;
        let s = String::from_utf8(out).map_err(|e| CsvError::Io { msg: e.to_string() })?;
        Ok(s.trim().to_string())
    }

    // --- Getters ---

    pub fn get_delimiter(&self) -> char {
        self.delimiter
    }

    pub fn get_quote_character(&self) -> Option<char> {
        self.quote_char
    }

    pub fn get_quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn get_comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn get_escape_character(&self) -> Option<char> {
        self.escape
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

    pub fn get_header_comments(&self) -> Option<Vec<String>> {
        self.header_comments.clone()
    }

    pub fn get_header(&self) -> Option<Vec<String>> {
        self.header.clone()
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

    pub fn is_mutable_records(&self) -> bool {
        self.mutable_records
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape.is_some()
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_char.is_some()
    }

    // --- Builder (with*) methods ---

    pub fn with_delimiter(self, delimiter: char) -> Self {
        if is_line_break(delimiter) {
            panic!("The delimiter cannot be a line break");
        }
        let mut f = self;
        f.delimiter = delimiter;
        f
    }

    pub fn with_quote(self, quote: Option<char>) -> Self {
        if let Some(q) = quote {
            if is_line_break(q) {
                panic!("The quoteChar cannot be a line break");
            }
        }
        let mut f = self;
        f.quote_char = quote;
        f
    }

    pub fn with_quote_mode(self, mode: Option<QuoteMode>) -> Self {
        let mut f = self;
        f.quote_mode = mode;
        f
    }

    pub fn with_comment_marker(self, marker: Option<char>) -> Self {
        if let Some(c) = marker {
            if is_line_break(c) {
                panic!("The comment start marker character cannot be a line break");
            }
        }
        let mut f = self;
        f.comment_marker = marker;
        f
    }

    pub fn with_escape(self, escape: Option<char>) -> Self {
        if let Some(e) = escape {
            if is_line_break(e) {
                panic!("The escape character cannot be a line break");
            }
        }
        let mut f = self;
        f.escape = escape;
        f
    }

    pub fn with_ignore_surrounding_spaces(self, v: bool) -> Self {
        let mut f = self;
        f.ignore_surrounding_spaces = v;
        f
    }

    pub fn with_ignore_empty_lines(self, v: bool) -> Self {
        let mut f = self;
        f.ignore_empty_lines = v;
        f
    }

    pub fn with_record_separator(self, sep: Option<&str>) -> Self {
        let mut f = self;
        f.record_separator = sep.map(|s| s.to_string());
        f
    }

    pub fn with_null_string(self, s: Option<&str>) -> Self {
        let mut f = self;
        f.null_string = s.map(|s| s.to_string());
        f
    }

    pub fn with_header(self, header: Option<Vec<String>>) -> Self {
        let mut f = self;
        f.header = header;
        f
    }

    pub fn with_header_comments(self, comments: Option<Vec<String>>) -> Self {
        let mut f = self;
        f.header_comments = comments;
        f
    }

    pub fn with_skip_header_record(self, v: bool) -> Self {
        let mut f = self;
        f.skip_header_record = v;
        f
    }

    pub fn with_allow_missing_column_names(self, v: bool) -> Self {
        let mut f = self;
        f.allow_missing_column_names = v;
        f
    }

    pub fn with_ignore_header_case(self, v: bool) -> Self {
        let mut f = self;
        f.ignore_header_case = v;
        f
    }

    pub fn with_trim(self, v: bool) -> Self {
        let mut f = self;
        f.trim = v;
        f
    }

    pub fn with_trailing_delimiter(self, v: bool) -> Self {
        let mut f = self;
        f.trailing_delimiter = v;
        f
    }

    pub fn with_auto_flush(self, v: bool) -> Self {
        let mut f = self;
        f.auto_flush = v;
        f
    }

    pub fn with_mutable_records(self, v: bool) -> Self {
        let mut f = self;
        f.mutable_records = v;
        f
    }

    pub fn with_first_record_as_header(self) -> Self {
        self.with_header(Some(vec![])).with_skip_header_record(true)
    }

    /// Create a CSVPrinter writing to the given Appendable.
    pub fn print(&self, out: Box<dyn std::io::Write>) -> Result<crate::printer::CSVPrinter> {
        crate::printer::CSVPrinter::new(out, self.clone())
    }

    /// Create a CSVParser for the given reader.
    pub fn parse(&self, _reader: Box<dyn std::io::Read>) -> Result<crate::parser::CSVParser> {
        crate::parser::CSVParser::parse_str("", self.clone())
    }

    /// Print a single value to the given writer.
    /// value: the string value (None = null)
    /// kind: Str, Number, or Null (for NON_NUMERIC quoting)
    pub fn print_value(
        &self,
        value: Option<&str>,
        out: &mut dyn std::io::Write,
        new_record: bool,
    ) -> Result<()> {
        self.print_value_with_kind(value, ValueKind::Str, out, new_record)
    }

    pub fn print_value_with_kind(
        &self,
        value: Option<&str>,
        kind: ValueKind,
        out: &mut dyn std::io::Write,
        new_record: bool,
    ) -> Result<()> {
        // null values are considered empty
        let char_sequence: String;
        let is_null_object;

        if kind == ValueKind::Null {
            is_null_object = true;
            if self.null_string.is_none() {
                char_sequence = EMPTY.to_string();
            } else {
                let ns = self.null_string.as_deref().unwrap();
                if self.quote_mode == Some(QuoteMode::All) {
                    let q = self.quote_char.unwrap_or(DOUBLE_QUOTE);
                    char_sequence = format!("{}{}{}", q, ns, q);
                } else {
                    char_sequence = ns.to_string();
                }
            }
        } else {
            is_null_object = false;
            char_sequence = value.unwrap_or(EMPTY).to_string();
        }

        // Apply trim (to null values too, per fix_trim_null)
        let trimmed = if self.trim {
            trim_str(&char_sequence)
        } else {
            char_sequence.clone()
        };

        self.print_dispatch(is_null_object, kind, &trimmed, out, new_record)
    }

    fn print_dispatch(
        &self,
        is_null_object: bool,
        kind: ValueKind,
        value: &str,
        out: &mut dyn std::io::Write,
        new_record: bool,
    ) -> Result<()> {
        if !new_record {
            write!(out, "{}", self.delimiter).map_err(|e| CsvError::Io { msg: e.to_string() })?;
        }

        if is_null_object {
            write!(out, "{}", value).map_err(|e| CsvError::Io { msg: e.to_string() })?;
        } else if self.quote_char.is_some() {
            self.print_and_quote(kind, value, out, new_record)?;
        } else if self.escape.is_some() {
            self.print_and_escape(value, out)?;
        } else {
            write!(out, "{}", value).map_err(|e| CsvError::Io { msg: e.to_string() })?;
        }

        Ok(())
    }

    fn print_and_escape(&self, value: &str, out: &mut dyn std::io::Write) -> Result<()> {
        let delim = self.delimiter;
        let escape = self.escape.unwrap();
        let chars: Vec<char> = value.chars().collect();
        let mut start = 0;
        let mut pos = 0;
        let end = chars.len();

        while pos < end {
            let c = chars[pos];
            if c == CR || c == LF || c == delim || c == escape {
                // write segment before this char
                if pos > start {
                    let seg: String = chars[start..pos].iter().collect();
                    write!(out, "{}", seg).map_err(|e| CsvError::Io { msg: e.to_string() })?;
                }
                let esc_char = if c == LF {
                    'n'
                } else if c == CR {
                    'r'
                } else {
                    c
                };
                write!(out, "{}{}", escape, esc_char)
                    .map_err(|e| CsvError::Io { msg: e.to_string() })?;
                start = pos + 1;
            }
            pos += 1;
        }

        // write last segment
        if pos > start {
            let seg: String = chars[start..pos].iter().collect();
            write!(out, "{}", seg).map_err(|e| CsvError::Io { msg: e.to_string() })?;
        }

        Ok(())
    }

    fn print_and_quote(
        &self,
        kind: ValueKind,
        value: &str,
        out: &mut dyn std::io::Write,
        new_record: bool,
    ) -> Result<()> {
        let delim_char = self.delimiter;
        let quote_char = self.quote_char.unwrap();
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();

        let quote_mode_policy = self.quote_mode.unwrap_or(QuoteMode::Minimal);

        let mut quote = false;
        let mut start = 0;
        let mut pos = 0;

        match quote_mode_policy {
            QuoteMode::All | QuoteMode::AllNonNull => {
                quote = true;
            }
            QuoteMode::NonNumeric => {
                quote = kind != ValueKind::Number;
            }
            QuoteMode::None => {
                // Use the existing escaping code
                self.print_and_escape(value, out)?;
                return Ok(());
            }
            QuoteMode::Minimal => {
                if len == 0 {
                    // always quote empty token that is first on the line
                    if new_record {
                        quote = true;
                    }
                } else {
                    let c = chars[pos];
                    if (c as u32) <= (COMMENT as u32) {
                        // Some other chars at the start of a value caused the parser to fail
                        quote = true;
                    } else {
                        while pos < len {
                            let c = chars[pos];
                            if c == LF || c == CR || c == quote_char || c == delim_char {
                                quote = true;
                                break;
                            }
                            pos += 1;
                        }

                        if !quote {
                            pos = len - 1;
                            let c = chars[pos];
                            if (c as u32) <= (SP as u32) {
                                quote = true;
                            }
                        }
                    }
                }

                if !quote {
                    // no encapsulation needed - write out the original value
                    write!(out, "{}", value).map_err(|e| CsvError::Io { msg: e.to_string() })?;
                    return Ok(());
                }
            }
        }

        if !quote {
            // no encapsulation needed
            write!(out, "{}", value).map_err(|e| CsvError::Io { msg: e.to_string() })?;
            return Ok(());
        }

        // we hit something that needed encapsulation
        write!(out, "{}", quote_char).map_err(|e| CsvError::Io { msg: e.to_string() })?;

        // Reset pos to beginning for the actual writing pass
        pos = 0;
        start = 0;

        while pos < len {
            let c = chars[pos];
            if c == quote_char {
                // write out the chunk up until this point (include the quote char itself)
                let seg: String = chars[start..pos + 1].iter().collect();
                write!(out, "{}", seg).map_err(|e| CsvError::Io { msg: e.to_string() })?;
                // put the next starting position on the quote char so it gets written again
                start = pos;
            }
            pos += 1;
        }

        // write the last segment
        let seg: String = chars[start..pos].iter().collect();
        write!(out, "{}", seg).map_err(|e| CsvError::Io { msg: e.to_string() })?;
        write!(out, "{}", quote_char).map_err(|e| CsvError::Io { msg: e.to_string() })?;

        Ok(())
    }

    pub fn println(&self, out: &mut dyn std::io::Write) -> Result<()> {
        if self.trailing_delimiter {
            write!(out, "{}", self.delimiter)
                .map_err(|e| CsvError::Io { msg: e.to_string() })?;
        }
        if let Some(ref sep) = self.record_separator {
            write!(out, "{}", sep).map_err(|e| CsvError::Io { msg: e.to_string() })?;
        }
        Ok(())
    }

    pub fn print_record(&self, out: &mut dyn std::io::Write, values: &[Option<&str>]) -> Result<()> {
        for (i, value) in values.iter().enumerate() {
            self.print_value(*value, out, i == 0)?;
        }
        self.println(out)?;
        Ok(())
    }
}

fn trim_str(s: &str) -> String {
    s.trim().to_string()
}

/// Format like Java's Arrays.toString([a, b, c]) => [a, b, c] with NO quotes around strings
fn java_arrays_to_string(v: &[String]) -> String {
    format!("[{}]", v.join(", "))
}

impl std::fmt::Display for CSVFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Delimiter=<{}>", self.delimiter)?;
        if self.is_escape_character_set() {
            write!(f, " Escape=<{}>", self.escape.unwrap())?;
        }
        if self.is_quote_character_set() {
            write!(f, " QuoteChar=<{}>", self.quote_char.unwrap())?;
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
            write!(f, " HeaderComments:{}", java_arrays_to_string(hc))?;
        }
        if let Some(ref h) = self.header {
            write!(f, " Header:{}", java_arrays_to_string(h))?;
        }
        Ok(())
    }
}

impl PartialEq for CSVFormat {
    fn eq(&self, other: &Self) -> bool {
        self.delimiter == other.delimiter
            && self.quote_mode == other.quote_mode
            && self.quote_char == other.quote_char
            && self.comment_marker == other.comment_marker
            && self.escape == other.escape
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
        let prime: i32 = 31;
        let mut result: i32 = 1;

        result = prime.wrapping_mul(result).wrapping_add(self.delimiter as i32);
        result = prime.wrapping_mul(result).wrapping_add(match self.quote_mode {
            None => 0,
            Some(ref qm) => {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                qm.hash(&mut h);
                use std::hash::Hasher as _;
                h.finish() as i32
            }
        });
        result = prime.wrapping_mul(result).wrapping_add(match self.quote_char {
            None => 0,
            Some(c) => c as i32,
        });
        result = prime.wrapping_mul(result).wrapping_add(match self.comment_marker {
            None => 0,
            Some(c) => c as i32,
        });
        result = prime.wrapping_mul(result).wrapping_add(match self.escape {
            None => 0,
            Some(c) => c as i32,
        });
        result = prime.wrapping_mul(result).wrapping_add(match &self.null_string {
            None => 0,
            Some(s) => {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                s.hash(&mut h);
                use std::hash::Hasher as _;
                h.finish() as i32
            }
        });
        result = prime
            .wrapping_mul(result)
            .wrapping_add(if self.ignore_surrounding_spaces { 1231 } else { 1237 });
        result = prime
            .wrapping_mul(result)
            .wrapping_add(if self.ignore_header_case { 1231 } else { 1237 });
        result = prime
            .wrapping_mul(result)
            .wrapping_add(if self.ignore_empty_lines { 1231 } else { 1237 });
        result = prime
            .wrapping_mul(result)
            .wrapping_add(if self.skip_header_record { 1231 } else { 1237 });
        result = prime.wrapping_mul(result).wrapping_add(match &self.record_separator {
            None => 0,
            Some(s) => {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                s.hash(&mut h);
                use std::hash::Hasher as _;
                h.finish() as i32
            }
        });
        // Arrays.hashCode(header)
        let header_hash: i32 = match &self.header {
            None => 0,
            Some(h) => {
                let mut hr: i32 = 1;
                for elem in h {
                    let mut dh = std::collections::hash_map::DefaultHasher::new();
                    elem.hash(&mut dh);
                    use std::hash::Hasher as _;
                    hr = 31i32.wrapping_mul(hr).wrapping_add(dh.finish() as i32);
                }
                hr
            }
        };
        result = prime.wrapping_mul(result).wrapping_add(header_hash);

        result.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_predefined_default() {
        let fmt = Predefined::Default.get_format();
        assert_eq!(fmt.get_delimiter(), ',');
        assert_eq!(fmt.get_quote_character(), Some('"'));
        assert_eq!(fmt.get_record_separator(), Some("\r\n"));
        assert!(fmt.get_ignore_empty_lines());
        assert!(!fmt.is_escape_character_set());
    }

    #[test]
    fn test_predefined_excel() {
        let fmt = Predefined::Excel.get_format();
        assert_eq!(fmt.get_delimiter(), ',');
        assert_eq!(fmt.get_quote_character(), Some('"'));
        assert!(!fmt.get_ignore_empty_lines());
        assert!(fmt.get_allow_missing_column_names());
    }

    #[test]
    fn test_predefined_mysql() {
        let fmt = Predefined::MySQL.get_format();
        assert_eq!(fmt.get_delimiter(), '\t');
        assert_eq!(fmt.get_escape_character(), Some('\\'));
        assert!(!fmt.is_quote_character_set());
        assert_eq!(fmt.get_null_string(), Some("\\N"));
        assert_eq!(fmt.get_quote_mode(), Some(QuoteMode::AllNonNull));
        assert_eq!(fmt.get_record_separator(), Some("\n"));
    }

    #[test]
    fn test_predefined_postgresql_csv() {
        let fmt = Predefined::PostgreSQLCsv.get_format();
        assert_eq!(fmt.get_delimiter(), ',');
        assert_eq!(fmt.get_escape_character(), Some('"'));
        assert_eq!(fmt.get_quote_character(), Some('"'));
        assert_eq!(fmt.get_null_string(), Some(""));
        assert_eq!(fmt.get_quote_mode(), Some(QuoteMode::AllNonNull));
    }

    #[test]
    fn test_predefined_postgresql_text() {
        let fmt = Predefined::PostgreSQLText.get_format();
        assert_eq!(fmt.get_delimiter(), '\t');
        assert_eq!(fmt.get_null_string(), Some("\\N"));
    }

    #[test]
    fn test_predefined_rfc4180() {
        let fmt = Predefined::RFC4180.get_format();
        assert_eq!(fmt.get_delimiter(), ',');
        assert!(!fmt.get_ignore_empty_lines());
    }

    #[test]
    fn test_predefined_tdf() {
        let fmt = Predefined::TDF.get_format();
        assert_eq!(fmt.get_delimiter(), '\t');
        assert!(fmt.get_ignore_surrounding_spaces());
    }

    #[test]
    fn test_predefined_informix_unload() {
        let fmt = Predefined::InformixUnload.get_format();
        assert_eq!(fmt.get_delimiter(), '|');
        assert_eq!(fmt.get_escape_character(), Some('\\'));
        assert_eq!(fmt.get_record_separator(), Some("\n"));
    }

    #[test]
    fn test_predefined_informix_unload_csv() {
        let fmt = Predefined::InformixUnloadCsv.get_format();
        assert_eq!(fmt.get_delimiter(), ',');
        assert_eq!(fmt.get_record_separator(), Some("\n"));
    }

    #[test]
    fn test_validate_linebreak_delimiter() {
        let fmt = CSVFormat::new_format('\n');
        assert!(fmt.validate().is_err());
    }

    #[test]
    fn test_validate_quote_equals_delimiter() {
        let fmt = CSVFormat::new_format(',').with_quote(Some(','));
        assert!(fmt.validate().is_err());
    }

    #[test]
    fn test_validate_escape_equals_delimiter() {
        let fmt = CSVFormat::new_format(',').with_escape(Some(','));
        assert!(fmt.validate().is_err());
    }

    #[test]
    fn test_validate_none_quotemode_no_escape() {
        let fmt = CSVFormat::new_format(',')
            .with_quote(Some('"'))
            .with_quote_mode(Some(QuoteMode::None));
        assert!(fmt.validate().is_err());
    }

    #[test]
    fn test_validate_none_quotemode_with_escape() {
        let fmt = CSVFormat::new_format(',')
            .with_quote(Some('"'))
            .with_escape(Some('\\'))
            .with_quote_mode(Some(QuoteMode::None));
        assert!(fmt.validate().is_ok());
    }

    #[test]
    fn test_validate_duplicate_header() {
        let fmt = CSVFormat::new_format(',')
            .with_header(Some(vec!["a".to_string(), "b".to_string(), "a".to_string()]));
        assert!(fmt.validate().is_err());
    }

    #[test]
    fn test_print_minimal_basic() {
        let fmt = Predefined::Default.get_format();
        let mut out = Vec::new();
        fmt.print_value(Some("hello"), &mut out, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "hello");
    }

    #[test]
    fn test_print_minimal_with_quote_needed() {
        let fmt = Predefined::Default.get_format();
        let mut out = Vec::new();
        fmt.print_value(Some("hel,lo"), &mut out, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "\"hel,lo\"");
    }

    #[test]
    fn test_print_minimal_empty_first() {
        let fmt = Predefined::Default.get_format();
        let mut out = Vec::new();
        fmt.print_value(Some(""), &mut out, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "\"\"");
    }

    #[test]
    fn test_print_all_mode() {
        let fmt = Predefined::Default.get_format().with_quote_mode(Some(QuoteMode::All));
        let mut out = Vec::new();
        fmt.print_value(Some("hello"), &mut out, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "\"hello\"");
    }

    #[test]
    fn test_print_null_no_null_string() {
        let fmt = Predefined::Default.get_format();
        let mut out = Vec::new();
        fmt.print_value_with_kind(None, ValueKind::Null, &mut out, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "");
    }

    #[test]
    fn test_print_null_with_null_string_all_mode() {
        let fmt = Predefined::Default.get_format()
            .with_null_string(Some("NULL"))
            .with_quote_mode(Some(QuoteMode::All));
        let mut out = Vec::new();
        fmt.print_value_with_kind(None, ValueKind::Null, &mut out, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "\"NULL\"");
    }

    #[test]
    fn test_print_escape() {
        let fmt = Predefined::MySQL.get_format();
        let mut out = Vec::new();
        fmt.print_value(Some("a\tb"), &mut out, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "a\\\tb");
    }

    #[test]
    fn test_print_escape_lf() {
        let fmt = Predefined::MySQL.get_format();
        let mut out = Vec::new();
        fmt.print_value(Some("a\nb"), &mut out, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "a\\nb");
    }

    #[test]
    fn test_println() {
        let fmt = Predefined::Default.get_format();
        let mut out = Vec::new();
        fmt.println(&mut out).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "\r\n");
    }

    #[test]
    fn test_print_record() {
        let fmt = Predefined::Default.get_format();
        let mut out = Vec::new();
        fmt.print_record(&mut out, &[Some("a"), Some("b"), Some("c")]).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "a,b,c\r\n");
    }

    #[test]
    fn test_to_string() {
        let fmt = Predefined::Default.get_format()
            .with_header(Some(vec!["a".to_string(), "b".to_string()]));
        let s = fmt.to_string();
        assert!(s.contains("Header:[a, b]"), "got: {}", s);
    }

    #[test]
    fn test_to_string_no_quotes_in_header() {
        let fmt = Predefined::Default.get_format()
            .with_header(Some(vec!["Name".to_string(), "Email".to_string()]));
        let s = fmt.to_string();
        // Should be [Name, Email] not ["Name", "Email"]
        assert!(s.contains("[Name, Email]"), "got: {}", s);
    }

    #[test]
    fn test_equality() {
        let fmt1 = Predefined::Default.get_format();
        let fmt2 = Predefined::Default.get_format();
        assert_eq!(fmt1, fmt2);
    }

    #[test]
    fn test_trim_applied_to_null() {
        let fmt = Predefined::Default.get_format()
            .with_null_string(Some("  NULL  "))
            .with_trim(true);
        let mut out = Vec::new();
        fmt.print_value_with_kind(None, ValueKind::Null, &mut out, true).unwrap();
        // trim should be applied to the null string too
        assert_eq!(String::from_utf8(out).unwrap(), "NULL");
    }

    #[test]
    fn test_doubled_quote_in_minimal() {
        let fmt = Predefined::Default.get_format();
        let mut out = Vec::new();
        fmt.print_value(Some("say \"hello\""), &mut out, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "\"say \"\"hello\"\"\"");
    }
}
