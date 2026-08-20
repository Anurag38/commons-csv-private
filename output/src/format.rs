use std::collections::HashSet;

use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;

// ─── Constants mirroring Java's Constants class ─────────────────────────────

const CR: char = '\r';
const LF: char = '\n';
const CRLF: &str = "\r\n";
const COMMA: char = ',';
const DOUBLE_QUOTE: char = '"';
const BACKSLASH: char = '\\';
const TAB: char = '\t';
const PIPE: char = '|';
const SQL_NULL_STRING: &str = "\\N";

// ─── CsvFormat ──────────────────────────────────────────────────────────────

/// CSV format specification, mirroring Java's `CSVFormat`.
///
/// This is an immutable value type. Use [`CsvFormat::builder()`] or the
/// predefined constructors (`CsvFormat::default_format()`, etc.) to obtain
/// instances.
#[derive(Debug, Clone)]
pub struct CsvFormat {
    pub(crate) allow_missing_column_names: bool,
    pub(crate) auto_flush: bool,
    pub(crate) comment_marker: Option<char>,
    pub(crate) delimiter: String,
    pub(crate) duplicate_header_mode: DuplicateHeaderMode,
    pub(crate) escape_character: Option<char>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) headers: Option<Vec<String>>,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) lenient_eof: bool,
    pub(crate) max_rows: i64,
    pub(crate) null_string: Option<String>,
    pub(crate) quote_character: Option<char>,
    pub(crate) quoted_null_string: String,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) record_separator: Option<String>,
    pub(crate) skip_header_record: bool,
    pub(crate) trailing_data: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trim: bool,
}

impl CsvFormat {
    // ── Predefined format constructors ──────────────────────────────────────

    /// Standard Comma Separated Value format (RFC 4180 but allowing empty lines).
    pub fn default_format() -> CsvFormat {
        CsvFormatBuilder::create().get().unwrap()
    }

    /// RFC 4180 format (no empty lines).
    pub fn rfc4180() -> CsvFormat {
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_ignore_empty_lines(false)
            .get()
            .unwrap()
    }

    /// Microsoft Excel format.
    pub fn excel() -> CsvFormat {
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .set_trailing_data(true)
            .set_lenient_eof(true)
            .get()
            .unwrap()
    }

    /// Tab-delimited format.
    pub fn tdf() -> CsvFormat {
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_delimiter(TAB)
            .set_ignore_surrounding_spaces(true)
            .get()
            .unwrap()
    }

    /// Informix UNLOAD format (pipe-delimited with backslash escape).
    pub fn informix_unload() -> CsvFormat {
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_delimiter(PIPE)
            .set_escape(Some(BACKSLASH))
            .set_quote(Some(DOUBLE_QUOTE))
            .set_record_separator_char(LF)
            .get()
            .unwrap()
    }

    /// Informix UNLOAD CSV format (comma-delimited, no escape).
    pub fn informix_unload_csv() -> CsvFormat {
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_delimiter(COMMA)
            .set_quote(Some(DOUBLE_QUOTE))
            .set_record_separator_char(LF)
            .get()
            .unwrap()
    }

    /// MongoDB CSV export format.
    pub fn mongodb_csv() -> CsvFormat {
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_delimiter(COMMA)
            .set_escape(Some(DOUBLE_QUOTE))
            .set_quote(Some(DOUBLE_QUOTE))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .get()
            .unwrap()
    }

    /// MongoDB TSV export format.
    pub fn mongodb_tsv() -> CsvFormat {
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_delimiter(TAB)
            .set_escape(Some(DOUBLE_QUOTE))
            .set_quote(Some(DOUBLE_QUOTE))
            .set_quote_mode(Some(QuoteMode::Minimal))
            .set_skip_header_record(false)
            .get()
            .unwrap()
    }

    /// MySQL SELECT INTO OUTFILE / LOAD DATA INFILE format.
    pub fn mysql() -> CsvFormat {
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_delimiter(TAB)
            .set_escape(Some(BACKSLASH))
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .set_record_separator_char(LF)
            .set_null_string(Some(SQL_NULL_STRING))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .get()
            .unwrap()
    }

    /// Oracle SQL*Loader format.
    pub fn oracle() -> CsvFormat {
        let sys_sep = "\n"; // use LF as system separator in Rust port
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_delimiter(COMMA)
            .set_escape(Some(BACKSLASH))
            .set_ignore_empty_lines(false)
            .set_quote(Some(DOUBLE_QUOTE))
            .set_null_string(Some(SQL_NULL_STRING))
            .set_trim(true)
            .set_record_separator(sys_sep)
            .set_quote_mode(Some(QuoteMode::Minimal))
            .get()
            .unwrap()
    }

    /// PostgreSQL CSV COPY format.
    pub fn postgresql_csv() -> CsvFormat {
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_delimiter(COMMA)
            .set_escape(None)
            .set_ignore_empty_lines(false)
            .set_quote(Some(DOUBLE_QUOTE))
            .set_record_separator_char(LF)
            .set_null_string(Some(""))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .get()
            .unwrap()
    }

    /// PostgreSQL Text COPY format.
    pub fn postgresql_text() -> CsvFormat {
        CsvFormatBuilder::create_from(CsvFormat::default_format())
            .set_delimiter(TAB)
            .set_escape(Some(BACKSLASH))
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .set_record_separator_char(LF)
            .set_null_string(Some(SQL_NULL_STRING))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .get()
            .unwrap()
    }

    // ── Builder ─────────────────────────────────────────────────────────────

    /// Returns a builder pre-filled with this format's settings.
    pub fn builder(&self) -> CsvFormatBuilder {
        CsvFormatBuilder::create_from(self.clone())
    }

    // ── Getters ─────────────────────────────────────────────────────────────

    pub fn get_delimiter(&self) -> &str {
        &self.delimiter
    }

    pub fn get_delimiter_char(&self) -> char {
        self.delimiter.chars().next().unwrap_or(',')
    }

    pub fn get_delimiter_chars(&self) -> Vec<char> {
        self.delimiter.chars().collect()
    }

    pub fn get_quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn get_escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn get_escape_char(&self) -> char {
        self.escape_character.unwrap_or('\0')
    }

    pub fn get_record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn get_null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn get_quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn get_comment_marker(&self) -> Option<char> {
        self.comment_marker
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

    pub fn get_trim(&self) -> bool {
        self.trim
    }

    pub fn get_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn get_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn get_header(&self) -> Option<&[String]> {
        self.headers.as_deref()
    }

    pub fn get_header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    pub fn get_duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    pub fn get_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn get_auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn get_lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn get_trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn get_max_rows(&self) -> i64 {
        self.max_rows
    }

    // ── Predicates ──────────────────────────────────────────────────────────

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    pub fn use_max_rows(&self) -> bool {
        self.max_rows > 0
    }

    pub fn use_row(&self, row_number: i64) -> bool {
        !self.use_max_rows() || row_number <= self.max_rows
    }

    /// Create a minimal format with the given single-char delimiter.
    pub fn new_format(delimiter: char) -> CsvFormat {
        CsvFormatBuilder::create()
            .set_delimiter_char(delimiter)
            .get()
            .unwrap()
    }

    // ── Value formatting ────────────────────────────────────────────────────

    /// Format a list of values into a CSV record string (including trailing delimiter and record separator).
    pub fn format_record(&self, values: &[Option<&str>]) -> Result<String, CsvError> {
        let mut out = String::new();
        for (i, v) in values.iter().enumerate() {
            self.print_value(*v, &mut out, i == 0)?;
        }
        if self.trailing_delimiter {
            out.push_str(&self.delimiter);
        }
        if let Some(ref rs) = self.record_separator {
            if !rs.is_empty() {
                out.push_str(rs);
            }
        }
        Ok(out)
    }

    /// Print a single value to `out`. `new_record` is true when this is the first field.
    pub fn print_value(
        &self,
        value: Option<&str>,
        out: &mut String,
        new_record: bool,
    ) -> Result<(), CsvError> {
        let charseq: &str = match value {
            None => {
                if self.null_string.is_none() {
                    ""
                } else if self.quote_mode == Some(QuoteMode::All) {
                    &self.quoted_null_string
                } else {
                    self.null_string.as_deref().unwrap_or("")
                }
            }
            Some(s) => s,
        };

        let charseq = if self.trim {
            charseq.trim()
        } else {
            charseq
        };

        if !new_record {
            out.push_str(&self.delimiter);
        }

        if value.is_none() {
            // null value rendered above; just append
            out.push_str(charseq);
        } else if self.is_quote_character_set() {
            self.print_with_quotes(value, charseq, out, new_record)?;
        } else if self.is_escape_character_set() {
            self.print_with_escapes(charseq, out)?;
        } else {
            out.push_str(charseq);
        }
        Ok(())
    }

    /// Write record separator (and optional trailing delimiter) to `out`.
    pub fn println_to(&self, out: &mut String) {
        if self.trailing_delimiter {
            out.push_str(&self.delimiter);
        }
        if let Some(sep) = &self.record_separator {
            out.push_str(sep);
        }
    }

    // ── Internal: escape-based printing ─────────────────────────────────────

    fn print_with_escapes(&self, charseq: &str, out: &mut String) -> Result<(), CsvError> {
        out.reserve(charseq.len() + 4);
        let delim_chars: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim_chars.len();
        let escape = self.escape_character.unwrap_or('\0');
        let quote_set = self.is_quote_character_set();
        let quote_char = self.quote_character.unwrap_or('\0');
        let comment_set = self.is_comment_marker_set();
        let comment_char = self.comment_marker.unwrap_or('\0');

        let chars: Vec<char> = charseq.chars().collect();
        let len = chars.len();
        let mut start = 0usize;
        let mut pos = 0usize;

        while pos < len {
            let c = chars[pos];
            let is_delim = self.is_delimiter_at(&chars, pos, &delim_chars, delim_len);
            let is_cr = c == CR;
            let is_lf = c == LF;
            let is_comment = comment_set && pos == 0 && c == comment_char;

            if is_cr || is_lf || c == escape || (quote_set && c == quote_char) || is_delim || is_comment {
                // flush segment
                if pos > start {
                    out.push_str(&charseq_slice(&chars, start, pos));
                }
                let escaped_char = if is_lf { 'n' } else if is_cr { 'r' } else { c };
                out.push(escape);
                out.push(escaped_char);

                if is_delim {
                    for i in 1..delim_len {
                        pos += 1;
                        out.push(escape);
                        out.push(chars[pos]);
                    }
                }
                start = pos + 1;
            }
            pos += 1;
        }
        if pos > start {
            out.push_str(&charseq_slice(&chars, start, pos));
        }
        Ok(())
    }

    // ── Internal: quote-based printing ──────────────────────────────────────

    fn print_with_quotes(
        &self,
        object: Option<&str>,
        charseq: &str,
        out: &mut String,
        new_record: bool,
    ) -> Result<(), CsvError> {
        out.reserve(charseq.len() + 2);
        let len = charseq.chars().count();
        let chars: Vec<char> = charseq.chars().collect();
        let delim_chars: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim_chars.len();
        let quote_char = self.quote_character.unwrap();
        let escape_char = if self.is_escape_character_set() {
            self.escape_character.unwrap()
        } else {
            quote_char
        };

        let mut quote_mode = self.quote_mode.unwrap_or(QuoteMode::Minimal);

        let mut do_quote = match quote_mode {
            QuoteMode::All | QuoteMode::AllNonNull => true,
            QuoteMode::NonNumeric => {
                // Quote only if the value cannot be parsed as a number (Double.parseDouble parity)
                charseq.parse::<f64>().is_err()
            }
            QuoteMode::None => {
                self.print_with_escapes(charseq, out)?;
                return Ok(());
            }
            QuoteMode::Minimal => {
                // determine below
                false
            }
        };

        if quote_mode == QuoteMode::Minimal {
            if len == 0 {
                if new_record {
                    do_quote = true;
                }
            } else {
                let first = chars[0];
                if (first as u32) <= ('#' as u32)
                    || first.is_whitespace()
                    || (self.is_comment_marker_set() && first == self.comment_marker.unwrap())
                {
                    do_quote = true;
                } else {
                    let mut pos = 0usize;
                    while pos < len {
                        let c = chars[pos];
                        if c == LF
                            || c == CR
                            || c == quote_char
                            || c == escape_char
                            || self.is_delimiter_at(&chars, pos, &delim_chars, delim_len)
                        {
                            do_quote = true;
                            break;
                        }
                        pos += 1;
                    }
                    if !do_quote {
                        // check last char
                        let last = chars[len - 1];
                        if (last as u32) <= (' ' as u32) || last.is_whitespace() {
                            do_quote = true;
                        } else if self.ends_with_delimiter_prefix(&chars, &delim_chars, delim_len) {
                            do_quote = true;
                        }
                    }
                }
            }
        }

        if !do_quote {
            out.push_str(charseq);
            return Ok(());
        }

        // Encapsulate
        out.push(quote_char);
        let mut start = 0usize;
        let mut pos = 0usize;
        while pos < len {
            let c = chars[pos];
            if c == quote_char || c == escape_char {
                out.push_str(&charseq_slice(&chars, start, pos));
                out.push(escape_char);
                start = pos;
            }
            pos += 1;
        }
        out.push_str(&charseq_slice(&chars, start, pos));
        out.push(quote_char);
        Ok(())
    }

    // ── Internal helpers ─────────────────────────────────────────────────────

    fn is_delimiter_at(
        &self,
        chars: &[char],
        pos: usize,
        delim: &[char],
        delim_len: usize,
    ) -> bool {
        if delim_len == 0 || chars[pos] != delim[0] {
            return false;
        }
        if pos + delim_len > chars.len() {
            return false;
        }
        for i in 1..delim_len {
            if chars[pos + i] != delim[i] {
                return false;
            }
        }
        true
    }

    fn ends_with_delimiter_prefix(
        &self,
        chars: &[char],
        delim: &[char],
        delim_len: usize,
    ) -> bool {
        if delim_len < 2 {
            return false;
        }
        let len = chars.len();
        let start_range = if len > delim_len - 1 {
            len - (delim_len - 1)
        } else {
            0
        };
        for start in start_range..len {
            let mut matching = true;
            for j in 0..delim_len {
                let idx = start + j;
                let c = if idx < len { chars[idx] } else { delim[idx - len] };
                if c != delim[j] {
                    matching = false;
                    break;
                }
            }
            if matching {
                return true;
            }
        }
        false
    }
}

// ─── Helper ─────────────────────────────────────────────────────────────────

fn charseq_slice(chars: &[char], start: usize, end: usize) -> String {
    chars[start..end].iter().collect()
}

// ─── CsvFormatBuilder ───────────────────────────────────────────────────────

/// Builder for [`CsvFormat`].
#[derive(Debug, Clone)]
pub struct CsvFormatBuilder {
    allow_missing_column_names: bool,
    auto_flush: bool,
    comment_marker: Option<char>,
    delimiter: String,
    duplicate_header_mode: DuplicateHeaderMode,
    escape_character: Option<char>,
    header_comments: Option<Vec<String>>,
    headers: Option<Vec<String>>,
    ignore_empty_lines: bool,
    ignore_header_case: bool,
    ignore_surrounding_spaces: bool,
    lenient_eof: bool,
    max_rows: i64,
    null_string: Option<String>,
    quote_character: Option<char>,
    quote_mode: Option<QuoteMode>,
    record_separator: Option<String>,
    skip_header_record: bool,
    trailing_data: bool,
    trailing_delimiter: bool,
    trim: bool,
}

impl CsvFormatBuilder {
    /// Creates a new default builder (delimiter=',', quote='"', record_sep="\r\n",
    /// ignore_empty_lines=true, dup_mode=AllowAll).
    pub fn create() -> Self {
        CsvFormatBuilder {
            allow_missing_column_names: false,
            auto_flush: false,
            comment_marker: None,
            delimiter: String::from(","),
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            escape_character: None,
            header_comments: None,
            headers: None,
            ignore_empty_lines: true,
            ignore_header_case: false,
            ignore_surrounding_spaces: false,
            lenient_eof: false,
            max_rows: 0,
            null_string: None,
            quote_character: Some('"'),
            quote_mode: None,
            record_separator: Some(CRLF.to_string()),
            skip_header_record: false,
            trailing_data: false,
            trailing_delimiter: false,
            trim: false,
        }
    }

    /// Creates a builder pre-filled from an existing `CsvFormat`.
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
            lenient_eof: fmt.lenient_eof,
            max_rows: fmt.max_rows,
            null_string: fmt.null_string,
            quote_character: fmt.quote_character,
            quote_mode: fmt.quote_mode,
            record_separator: fmt.record_separator,
            skip_header_record: fmt.skip_header_record,
            trailing_data: fmt.trailing_data,
            trailing_delimiter: fmt.trailing_delimiter,
            trim: fmt.trim,
        }
    }

    // ── Setters ─────────────────────────────────────────────────────────────

    pub fn set_delimiter(mut self, delimiter: impl Into<String>) -> Self {
        let s: String = delimiter.into();
        assert!(!s.is_empty(), "Delimiter must not be empty");
        assert!(!s.contains(CR) && !s.contains(LF), "Delimiter must not contain CR or LF");
        self.delimiter = s;
        self
    }

    pub fn set_delimiter_char(mut self, c: char) -> Self {
        assert!(c != CR && c != LF, "Delimiter must not contain CR or LF");
        self.delimiter = c.to_string();
        self
    }

    pub fn set_quote(mut self, q: Option<char>) -> Self {
        if let Some(c) = q {
            assert!(c != CR && c != LF, "Quote character must not be CR or LF");
        }
        self.quote_character = q;
        self
    }

    pub fn set_escape(mut self, e: Option<char>) -> Self {
        if let Some(c) = e {
            assert!(c != CR && c != LF, "Escape character must not be CR or LF");
        }
        self.escape_character = e;
        self
    }

    pub fn set_record_separator(mut self, sep: impl Into<String>) -> Self {
        self.record_separator = Some(sep.into());
        self
    }

    pub fn set_record_separator_char(mut self, c: char) -> Self {
        self.record_separator = Some(c.to_string());
        self
    }

    pub fn set_record_separator_opt(mut self, sep: Option<String>) -> Self {
        self.record_separator = sep;
        self
    }

    pub fn set_null_string(mut self, s: Option<impl Into<String>>) -> Self {
        self.null_string = s.map(|v| v.into());
        self
    }

    pub fn set_quote_mode(mut self, mode: Option<QuoteMode>) -> Self {
        self.quote_mode = mode;
        self
    }

    pub fn set_comment_marker(mut self, c: Option<char>) -> Self {
        if let Some(ch) = c {
            assert!(ch != CR && ch != LF, "Comment marker must not be CR or LF");
        }
        self.comment_marker = c;
        self
    }

    /// Maps `true` → `DuplicateHeaderMode::AllowAll`, `false` → `DuplicateHeaderMode::AllowEmpty`.
    pub fn set_allow_duplicate_header_names(mut self, allow: bool) -> Self {
        self.duplicate_header_mode = if allow {
            DuplicateHeaderMode::AllowAll
        } else {
            DuplicateHeaderMode::AllowEmpty
        };
        self
    }

    pub fn set_ignore_empty_lines(mut self, v: bool) -> Self {
        self.ignore_empty_lines = v;
        self
    }

    pub fn set_ignore_header_case(mut self, v: bool) -> Self {
        self.ignore_header_case = v;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.ignore_surrounding_spaces = v;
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

    pub fn set_trailing_data(mut self, v: bool) -> Self {
        self.trailing_data = v;
        self
    }

    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.skip_header_record = v;
        self
    }

    pub fn set_header(mut self, header: Option<Vec<String>>) -> Self {
        self.headers = header;
        self
    }

    pub fn set_header_comments(mut self, comments: Option<Vec<String>>) -> Self {
        self.header_comments = comments;
        self
    }

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        self.duplicate_header_mode = mode;
        self
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v;
        self
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.auto_flush = v;
        self
    }

    pub fn set_lenient_eof(mut self, v: bool) -> Self {
        self.lenient_eof = v;
        self
    }

    pub fn set_max_rows(mut self, v: i64) -> Self {
        self.max_rows = v;
        self
    }

    // ── Build ────────────────────────────────────────────────────────────────

    /// Validates and builds the `CsvFormat`.
    pub fn get(self) -> Result<CsvFormat, CsvError> {
        // Compute quoted_null_string
        let effective_quote = self.quote_character.unwrap_or(DOUBLE_QUOTE);
        let qns = match &self.null_string {
            Some(ns) => format!("{}{}{}", effective_quote, ns, effective_quote),
            None => format!("{}{}",  effective_quote, effective_quote),
        };

        let fmt = CsvFormat {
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
            lenient_eof: self.lenient_eof,
            max_rows: self.max_rows,
            null_string: self.null_string,
            quote_character: self.quote_character,
            quoted_null_string: qns,
            quote_mode: self.quote_mode,
            record_separator: self.record_separator,
            skip_header_record: self.skip_header_record,
            trailing_data: self.trailing_data,
            trailing_delimiter: self.trailing_delimiter,
            trim: self.trim,
        };

        fmt.validate()?;
        Ok(fmt)
    }

    /// Alias for `get()` for ergonomics.
    pub fn build(self) -> Result<CsvFormat, CsvError> {
        self.get()
    }
}

// ─── Validation ──────────────────────────────────────────────────────────────

impl CsvFormat {
    fn validate(&self) -> Result<(), CsvError> {
        let delim = &self.delimiter;

        if let Some(q) = self.quote_character {
            if delim.contains(q) {
                return Err(CsvError::Message(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    q
                )));
            }
        }
        if let Some(e) = self.escape_character {
            if delim.contains(e) {
                return Err(CsvError::Message(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    e
                )));
            }
        }
        if let Some(cm) = self.comment_marker {
            if delim.contains(cm) {
                return Err(CsvError::Message(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if let (Some(q), Some(cm)) = (self.quote_character, self.comment_marker) {
            if q == cm {
                return Err(CsvError::Message(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if let (Some(e), Some(cm)) = (self.escape_character, self.comment_marker) {
            if e == cm {
                return Err(CsvError::Message(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err(CsvError::Message(
                "Quote mode set to NONE but no escape character is set".to_string(),
            ));
        }

        // Duplicate header validation
        if let Some(hdrs) = &self.headers {
            if self.duplicate_header_mode != DuplicateHeaderMode::AllowAll {
                let empty_dups_allowed =
                    self.duplicate_header_mode == DuplicateHeaderMode::AllowEmpty;
                let mut seen = HashSet::new();
                for h in hdrs {
                    let blank = h.trim().is_empty();
                    let key = if blank { "" } else { h.as_str() };
                    if !seen.insert(key.to_string()) {
                        if !(blank && empty_dups_allowed) {
                            return Err(CsvError::DuplicateHeader(format!(
                                "The header contains a duplicate name: \"{}\"",
                                h
                            )));
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

// ─── PartialEq ───────────────────────────────────────────────────────────────

impl std::fmt::Display for CsvFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CsvFormat[delimiter={:?}", self.delimiter)?;
        if let Some(q) = self.quote_character { write!(f, ", quote={:?}", q)?; }
        if let Some(e) = self.escape_character { write!(f, ", escape={:?}", e)?; }
        if let Some(cm) = self.comment_marker { write!(f, ", commentMarker={:?}", cm)?; }
        if let Some(m) = self.quote_mode { write!(f, ", quoteMode={:?}", m)?; }
        if let Some(rs) = &self.record_separator { write!(f, ", recordSeparator={:?}", rs)?; }
        if let Some(ns) = &self.null_string { write!(f, ", nullString={:?}", ns)?; }
        write!(f, ", ignoreEmptyLines={}", self.ignore_empty_lines)?;
        write!(f, ", ignoreSurroundingSpaces={}", self.ignore_surrounding_spaces)?;
        write!(f, ", ignoreHeaderCase={}", self.ignore_header_case)?;
        write!(f, ", trim={}", self.trim)?;
        write!(f, ", skipHeaderRecord={}", self.skip_header_record)?;
        write!(f, ", allowMissingColumnNames={}", self.allow_missing_column_names)?;
        write!(f, ", trailingDelimiter={}", self.trailing_delimiter)?;
        write!(f, "]")
    }
}

impl PartialEq for CsvFormat {
    fn eq(&self, other: &Self) -> bool {
        self.allow_missing_column_names == other.allow_missing_column_names
            && self.auto_flush == other.auto_flush
            && self.comment_marker == other.comment_marker
            && self.delimiter == other.delimiter
            && self.duplicate_header_mode == other.duplicate_header_mode
            && self.escape_character == other.escape_character
            && self.header_comments == other.header_comments
            && self.headers == other.headers
            && self.ignore_empty_lines == other.ignore_empty_lines
            && self.ignore_header_case == other.ignore_header_case
            && self.ignore_surrounding_spaces == other.ignore_surrounding_spaces
            && self.lenient_eof == other.lenient_eof
            && self.max_rows == other.max_rows
            && self.null_string == other.null_string
            && self.quote_character == other.quote_character
            && self.quote_mode == other.quote_mode
            && self.quoted_null_string == other.quoted_null_string
            && self.record_separator == other.record_separator
            && self.skip_header_record == other.skip_header_record
            && self.trailing_data == other.trailing_data
            && self.trailing_delimiter == other.trailing_delimiter
            && self.trim == other.trim
    }
}

// ─── Predefined enum ─────────────────────────────────────────────────────────

/// Mirrors Java's `CSVFormat.Predefined` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Predefined {
    Default,
    Excel,
    InformixUnload,
    InformixUnloadCsv,
    MongoDbCsv,
    MongoDbTsv,
    MySql,
    Oracle,
    PostgreSqlCsv,
    PostgreSqlText,
    Rfc4180,
    Tdf,
}

impl Predefined {
    /// Returns the `CsvFormat` for this predefined variant.
    pub fn get_format(&self) -> CsvFormat {
        match self {
            Predefined::Default => CsvFormat::default_format(),
            Predefined::Excel => CsvFormat::excel(),
            Predefined::InformixUnload => CsvFormat::informix_unload(),
            Predefined::InformixUnloadCsv => CsvFormat::informix_unload_csv(),
            Predefined::MongoDbCsv => CsvFormat::mongodb_csv(),
            Predefined::MongoDbTsv => CsvFormat::mongodb_tsv(),
            Predefined::MySql => CsvFormat::mysql(),
            Predefined::Oracle => CsvFormat::oracle(),
            Predefined::PostgreSqlCsv => CsvFormat::postgresql_csv(),
            Predefined::PostgreSqlText => CsvFormat::postgresql_text(),
            Predefined::Rfc4180 => CsvFormat::rfc4180(),
            Predefined::Tdf => CsvFormat::tdf(),
        }
    }
}

/// Look up a `Predefined` variant by its Java enum name (case-insensitive).
pub fn value_of(name: &str) -> Option<Predefined> {
    match name.to_uppercase().as_str() {
        "DEFAULT" => Some(Predefined::Default),
        "EXCEL" => Some(Predefined::Excel),
        "INFORMIX_UNLOAD" => Some(Predefined::InformixUnload),
        "INFORMIX_UNLOAD_CSV" => Some(Predefined::InformixUnloadCsv),
        "MONGODB_CSV" => Some(Predefined::MongoDbCsv),
        "MONGODB_TSV" => Some(Predefined::MongoDbTsv),
        "MYSQL" => Some(Predefined::MySql),
        "ORACLE" => Some(Predefined::Oracle),
        "POSTGRESQL_CSV" => Some(Predefined::PostgreSqlCsv),
        "POSTGRESQL_TEXT" => Some(Predefined::PostgreSqlText),
        "RFC4180" => Some(Predefined::Rfc4180),
        "TDF" => Some(Predefined::Tdf),
        _ => None,
    }
}
