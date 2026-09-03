use crate::constants::{BACKSLASH, COMMA, CRLF, DOUBLE_QUOTE_CHAR, EMPTY, LF, PIPE, SP, TAB};
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;


// ── helpers ──────────────────────────────────────────────────────────────────

fn is_line_break(c: char) -> bool {
    c == '\n' || c == '\r'
}

fn is_line_break_opt(c: Option<char>) -> bool {
    c.map(is_line_break).unwrap_or(false)
}

// ── Predefined enum ──────────────────────────────────────────────────────────

/// Predefined CSV format variants (mirrors Java's `CSVFormat.Predefined` enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Predefined {
    Default,
    Excel,
    InformixUnload,
    InformixUnloadCsv,
    MySql,
    PostgreSqlCsv,
    PostgreSqlText,
    Rfc4180,
    Tdf,
}

impl Predefined {
    /// Returns the `CSVFormat` corresponding to this predefined variant.
    pub fn get_format(&self) -> CSVFormat {
        match self {
            Predefined::Default => CSVFormat::default_format(),
            Predefined::Excel => CSVFormat::excel_format(),
            Predefined::InformixUnload => CSVFormat::informix_unload_format(),
            Predefined::InformixUnloadCsv => CSVFormat::informix_unload_csv_format(),
            Predefined::MySql => CSVFormat::mysql_format(),
            Predefined::PostgreSqlCsv => CSVFormat::postgresql_csv_format(),
            Predefined::PostgreSqlText => CSVFormat::postgresql_text_format(),
            Predefined::Rfc4180 => CSVFormat::rfc4180_format(),
            Predefined::Tdf => CSVFormat::tdf_format(),
        }
    }
}

// ── CSVFormat ─────────────────────────────────────────────────────────────────

/// Specifies the format of a CSV file (immutable value-type).
/// Clone-and-modify via `with_*` builder methods.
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
    pub(crate) first_record_as_header: bool,
}

impl CSVFormat {
    // ── internal constructor (already-validated) ─────────────────────────────

    fn new_unchecked(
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
        CSVFormat {
            delimiter,
            quote_character,
            quote_mode,
            comment_marker,
            escape_character,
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
            first_record_as_header: false,
        }
    }

    // ── predefined formats (pub(crate) so tests can use them) ─────────────────

    /// Standard comma separated format (DEFAULT).
    pub fn default_format() -> Self {
        CSVFormat::new_unchecked(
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

    fn excel_format() -> Self {
        let mut f = Self::default_format();
        f.ignore_empty_lines = false;
        f.allow_missing_column_names = true;
        f
    }

    fn informix_unload_format() -> Self {
        let mut f = Self::default_format();
        f.delimiter = PIPE;
        f.escape_character = Some(BACKSLASH);
        f.quote_character = Some(DOUBLE_QUOTE_CHAR);
        f.record_separator = Some(LF.to_string());
        f
    }

    fn informix_unload_csv_format() -> Self {
        let mut f = Self::default_format();
        f.delimiter = COMMA;
        f.quote_character = Some(DOUBLE_QUOTE_CHAR);
        f.record_separator = Some(LF.to_string());
        f
    }

    fn mysql_format() -> Self {
        let mut f = Self::default_format();
        f.delimiter = TAB;
        f.escape_character = Some(BACKSLASH);
        f.ignore_empty_lines = false;
        f.quote_character = None;
        f.record_separator = Some(LF.to_string());
        f.null_string = Some("\\N".to_string());
        f.quote_mode = Some(QuoteMode::AllNonNull);
        f
    }

    fn postgresql_csv_format() -> Self {
        let mut f = Self::default_format();
        f.delimiter = COMMA;
        f.escape_character = Some(DOUBLE_QUOTE_CHAR);
        f.ignore_empty_lines = false;
        f.quote_character = Some(DOUBLE_QUOTE_CHAR);
        f.record_separator = Some(LF.to_string());
        f.null_string = Some(EMPTY.to_string());
        f.quote_mode = Some(QuoteMode::AllNonNull);
        f
    }

    fn postgresql_text_format() -> Self {
        let mut f = Self::default_format();
        f.delimiter = TAB;
        f.escape_character = Some(DOUBLE_QUOTE_CHAR);
        f.ignore_empty_lines = false;
        f.quote_character = Some(DOUBLE_QUOTE_CHAR);
        f.record_separator = Some(LF.to_string());
        f.null_string = Some("\\N".to_string());
        f.quote_mode = Some(QuoteMode::AllNonNull);
        f
    }

    fn rfc4180_format() -> Self {
        let mut f = Self::default_format();
        f.ignore_empty_lines = false;
        f
    }

    fn tdf_format() -> Self {
        let mut f = Self::default_format();
        f.delimiter = TAB;
        f.ignore_surrounding_spaces = true;
        f
    }

    // ── public constructors ────────────────────────────────────────────────────

    /// Creates a new format with the given delimiter and all other options at defaults/null.
    pub fn new_format(delimiter: char) -> Result<Self, CsvError> {
        if is_line_break(delimiter) {
            return Err(CsvError::IllegalArgument(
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
            first_record_as_header: false,
        })
    }

    /// Gets a predefined format by name (mirrors `CSVFormat.valueOf(String)` in Java).
    pub fn value_of(name: &str) -> Result<Self, CsvError> {
        match name {
            "Default" => Ok(Predefined::Default.get_format()),
            "Excel" => Ok(Predefined::Excel.get_format()),
            "InformixUnload" => Ok(Predefined::InformixUnload.get_format()),
            "InformixUnloadCsv" => Ok(Predefined::InformixUnloadCsv.get_format()),
            "MySQL" | "MySql" => Ok(Predefined::MySql.get_format()),
            "PostgreSQLCsv" | "PostgreSqlCsv" => Ok(Predefined::PostgreSqlCsv.get_format()),
            "PostgreSQLText" | "PostgreSqlText" => Ok(Predefined::PostgreSqlText.get_format()),
            "RFC4180" | "Rfc4180" => Ok(Predefined::Rfc4180.get_format()),
            "TDF" | "Tdf" => Ok(Predefined::Tdf.get_format()),
            _ => Err(CsvError::IllegalArgument(format!(
                "Unknown predefined format: {}",
                name
            ))),
        }
    }

    // ── validate ───────────────────────────────────────────────────────────────

    /// Validates the format configuration; returns `Err(IllegalArgument)` if invalid.
    pub fn validate(&self) -> Result<(), CsvError> {
        if is_line_break(self.delimiter) {
            return Err(CsvError::IllegalArgument(
                "The delimiter cannot be a line break".to_string(),
            ));
        }
        if let Some(qc) = self.quote_character {
            if self.delimiter == qc {
                return Err(CsvError::IllegalArgument(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    qc
                )));
            }
        }
        if let Some(esc) = self.escape_character {
            if self.delimiter == esc {
                return Err(CsvError::IllegalArgument(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    esc
                )));
            }
        }
        if let Some(cm) = self.comment_marker {
            if self.delimiter == cm {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if let (Some(qc), Some(cm)) = (self.quote_character, self.comment_marker) {
            if qc == cm {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if let (Some(esc), Some(cm)) = (self.escape_character, self.comment_marker) {
            if esc == cm {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err(CsvError::IllegalArgument(
                "No quotes mode set but no escape character is set".to_string(),
            ));
        }
        // validate header for duplicates
        if let Some(hdr) = &self.header {
            let mut seen = std::collections::HashSet::new();
            for h in hdr {
                if !seen.insert(h.as_str()) {
                    return Err(CsvError::IllegalArgument(format!(
                        "The header contains a duplicate entry: '{}' in {:?}",
                        h, hdr
                    )));
                }
            }
        }
        Ok(())
    }

    // ── getters ────────────────────────────────────────────────────────────────

    /// Returns the delimiter character.
    pub fn delimiter(&self) -> char {
        self.delimiter
    }

    /// Returns the quote character, or `None` if quoting is disabled.
    pub fn quote_character(&self) -> Option<char> {
        self.quote_character
    }

    /// Returns the quote mode.
    pub fn quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    /// Returns the comment marker, or `None` if commenting is disabled.
    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    /// Returns the escape character, or `None` if escaping is disabled.
    pub fn escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn header(&self) -> Option<&[String]> {
        self.header.as_deref()
    }

    pub fn header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    pub fn skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn trim(&self) -> bool {
        self.trim
    }

    pub fn trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn is_mutable_records(&self) -> bool {
        self.mutable_records
    }

    pub fn first_record_as_header(&self) -> bool {
        self.first_record_as_header
    }

    // is_* convenience booleans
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

    // ── fallible builder methods ───────────────────────────────────────────────

    /// Returns a new `CSVFormat` with the delimiter set to the specified character.
    pub fn with_delimiter(self, delimiter: char) -> Result<Self, CsvError> {
        if is_line_break(delimiter) {
            return Err(CsvError::IllegalArgument(
                "The delimiter cannot be a line break".to_string(),
            ));
        }
        let mut f = self;
        f.delimiter = delimiter;
        f.validate()?;
        Ok(f)
    }

    /// Returns a new `CSVFormat` with the quote character set.
    pub fn with_quote(self, quote: Option<char>) -> Result<Self, CsvError> {
        if is_line_break_opt(quote) {
            return Err(CsvError::IllegalArgument(
                "The quoteChar cannot be a line break".to_string(),
            ));
        }
        let mut f = self;
        f.quote_character = quote;
        f.validate()?;
        Ok(f)
    }

    /// Returns a new `CSVFormat` with the comment marker set.
    pub fn with_comment_marker(self, marker: Option<char>) -> Result<Self, CsvError> {
        if is_line_break_opt(marker) {
            return Err(CsvError::IllegalArgument(
                "The comment start marker character cannot be a line break".to_string(),
            ));
        }
        let mut f = self;
        f.comment_marker = marker;
        f.validate()?;
        Ok(f)
    }

    /// Returns a new `CSVFormat` with the escape character set.
    pub fn with_escape(self, escape: Option<char>) -> Result<Self, CsvError> {
        if is_line_break_opt(escape) {
            return Err(CsvError::IllegalArgument(
                "The escape character cannot be a line break".to_string(),
            ));
        }
        let mut f = self;
        f.escape_character = escape;
        f.validate()?;
        Ok(f)
    }

    /// Returns a new `CSVFormat` with the given quote mode.
    /// Fallible because QuoteMode::None requires an escape character.
    pub fn with_quote_mode(self, mode: Option<QuoteMode>) -> Result<Self, CsvError> {
        let mut f = self;
        f.quote_mode = mode;
        f.validate()?;
        Ok(f)
    }

    /// Returns a new `CSVFormat` with the header set (fallible: validates for duplicates).
    pub fn with_header(self, header: Option<Vec<String>>) -> Result<Self, CsvError> {
        let mut f = self;
        f.header = header;
        f.validate()?;
        Ok(f)
    }

    // ── infallible builder methods ─────────────────────────────────────────────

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

    pub fn with_record_separator_str(self, sep: impl Into<String>) -> Self {
        let mut f = self;
        f.record_separator = Some(sep.into());
        f
    }

    pub fn with_record_separator(self, sep: Option<String>) -> Self {
        let mut f = self;
        f.record_separator = sep;
        f
    }

    pub fn with_null_string(self, s: Option<String>) -> Self {
        let mut f = self;
        f.null_string = s;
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
        // mirrors Java: withHeader().withSkipHeaderRecord()
        let mut f = self;
        f.first_record_as_header = true;
        // empty header signals "auto-detect from first record"
        f.header = Some(Vec::new());
        f.skip_header_record = true;
        f
    }

    // ── printing helpers ───────────────────────────────────────────────────────

    /// Append a single value to `out`, with quoting/escaping as required.
    pub(crate) fn print_value(&self, out: &mut String, value: &str, new_record: bool) {
        if !new_record {
            out.push(self.delimiter);
        }
        if self.is_quote_character_set() {
            self.print_and_quote(out, value, new_record);
        } else if self.is_escape_character_set() {
            self.print_and_escape(out, value);
        } else {
            out.push_str(value);
        }
    }

    fn print_and_escape(&self, out: &mut String, value: &str) {
        let esc = self.escape_character.unwrap();
        let delim = self.delimiter;
        let mut start = 0usize;
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();
        out.reserve(len * 2);
        let mut pos = 0usize;
        while pos < len {
            let c = chars[pos];
            if c == '\r' || c == '\n' || c == delim || c == esc {
                // flush segment before
                for &ch in &chars[start..pos] {
                    out.push(ch);
                }
                out.push(esc);
                if c == '\n' {
                    out.push('n');
                } else if c == '\r' {
                    out.push('r');
                } else {
                    out.push(c);
                }
                start = pos + 1;
            }
            pos += 1;
        }
        for &ch in &chars[start..pos] {
            out.push(ch);
        }
    }

    fn print_and_quote(&self, out: &mut String, value: &str, new_record: bool) {
        let quote_char = self.quote_character.unwrap();
        let delim = self.delimiter;
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();

        let quote_mode = self.quote_mode.unwrap_or(QuoteMode::Minimal);

        let mut do_quote = match quote_mode {
            QuoteMode::All | QuoteMode::AllNonNull => true,
            QuoteMode::NonNumeric => true, // all strings are non-numeric
            QuoteMode::None => {
                // use escape mode instead
                self.print_and_escape(out, value);
                return;
            }
            QuoteMode::Minimal => {
                if len == 0 {
                    new_record
                } else {
                    let first = chars[0];
                    if (first as u32) <= ('#' as u32) {
                        true
                    } else {
                        let mut need = false;
                        for &c in &chars {
                            if c == '\n' || c == '\r' || c == quote_char || c == delim {
                                need = true;
                                break;
                            }
                        }
                        if !need && !chars.is_empty() {
                            let last = *chars.last().unwrap();
                            if (last as u32) <= (SP as u32) {
                                need = true;
                            }
                        }
                        need
                    }
                }
            }
        };

        if !do_quote {
            out.push_str(value);
            return;
        }

        out.push(quote_char);
        let mut start = 0usize;
        let mut pos = 0usize;
        while pos < len {
            let c = chars[pos];
            if c == quote_char {
                // write up to and including this quote (doubled)
                let seg: String = chars[start..pos + 1].iter().collect();
                out.push_str(&seg);
                start = pos; // will re-write the quote char
            }
            pos += 1;
        }
        let seg: String = chars[start..pos].iter().collect();
        out.push_str(&seg);
        out.push(quote_char);
    }

    /// Appends the record terminator (trailing delimiter if set, then record separator).
    pub(crate) fn println_to(&self, out: &mut String) {
        if self.trailing_delimiter {
            out.push(self.delimiter);
        }
        if let Some(sep) = &self.record_separator {
            out.push_str(sep);
        }
    }

    // ── public API ─────────────────────────────────────────────────────────────

    /// Formats the given values as a single CSV record string (trimmed).
    pub fn format(&self, values: &[&str]) -> Result<String, CsvError> {
        let mut buf: Vec<u8> = Vec::new();
        {
            let mut printer = crate::printer::CSVPrinter::new(&mut buf, self.clone())?;
            printer.print_record(values)?;
        }
        let s = String::from_utf8(buf).map_err(|e| CsvError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
        Ok(s.trim().to_string())
    }

    /// Returns a `CSVPrinter` writing to the given `Write` target.
    pub fn print<W: std::io::Write>(&self, out: W) -> Result<crate::printer::CSVPrinter<W>, CsvError> {
        crate::printer::CSVPrinter::new(out, self.clone())
    }

    /// Parses the given reader with this format.
    pub fn parse<R: std::io::Read>(
        &self,
        reader: R,
    ) -> Result<crate::parser::CSVParser<R>, CsvError> {
        crate::parser::CSVParser::new(reader, self.clone())
    }
}

