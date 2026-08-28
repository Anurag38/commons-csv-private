// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! Specifies the format of a CSV file and parses/prints input.
//!
//! Ported from `org.apache.commons.csv.CSVFormat`.

use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::io::{self, Read, Write};
use crate::constants::*;
use crate::quote_mode::QuoteMode;
use crate::parser::CSVParser;
use crate::printer::CSVPrinter;
use crate::{CsvError, Result};

/// Specifies the format of a CSV file.
///
/// Instances are immutable; use `with_*` methods to create modified copies.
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

/// Java-compatible PartialEq: matches the fields compared in CSVFormat.equals().
/// Fields compared: delimiter, quoteMode, quoteCharacter, commentMarker, escapeCharacter,
/// nullString, header, ignoreSurroundingSpaces, ignoreEmptyLines, skipHeaderRecord, recordSeparator.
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

/// Java-compatible Hash: folds delimiter, quoteMode, quoteCharacter, commentMarker,
/// escapeCharacter, nullString, ignoreSurroundingSpaces, ignoreHeaderCase, ignoreEmptyLines,
/// skipHeaderRecord, recordSeparator, header.
impl Hash for CSVFormat {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.delimiter.hash(state);
        self.quote_mode.hash(state);
        self.quote_char.hash(state);
        self.comment_marker.hash(state);
        self.escape.hash(state);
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
    c == LF || c == CR
}

impl CSVFormat {
    // -----------------------------------------------------------------------
    // Predefined formats
    // -----------------------------------------------------------------------

    /// Returns the DEFAULT predefined format.
    pub fn default() -> CSVFormat {
        CSVFormat {
            delimiter: COMMA,
            quote_char: Some(DOUBLE_QUOTE_CHAR),
            quote_mode: None,
            comment_marker: None,
            escape: None,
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

    /// Excel CSV format.
    pub fn excel() -> CSVFormat {
        CSVFormat::default()
            .with_ignore_empty_lines(false)
            .with_allow_missing_column_names(true)
    }

    /// INFORMIX_UNLOAD format: pipe delimiter, double-quote, backslash escape, LF separator.
    pub fn informix_unload() -> CSVFormat {
        CSVFormat::default()
            .with_delimiter(PIPE)
            .with_escape_char(BACKSLASH)
            .with_quote_char(DOUBLE_QUOTE_CHAR)
            .with_record_separator_str("\n")
    }

    /// INFORMIX_UNLOAD_CSV format: comma delimiter, double-quote, LF separator.
    pub fn informix_unload_csv() -> CSVFormat {
        CSVFormat::default()
            .with_delimiter(COMMA)
            .with_quote_char(DOUBLE_QUOTE_CHAR)
            .with_record_separator_str("\n")
    }

    /// MySQL format: tab delimiter, backslash escape, no quote, LF separator.
    pub fn mysql() -> CSVFormat {
        CSVFormat::default()
            .with_delimiter(TAB)
            .with_escape_char(BACKSLASH)
            .with_ignore_empty_lines(false)
            .with_quote(None)
            .with_record_separator_str("\n")
            .with_null_string("\\N")
            .with_quote_mode(QuoteMode::ALL_NON_NULL)
    }

    /// PostgreSQL CSV format.
    pub fn postgresql_csv() -> CSVFormat {
        CSVFormat::default()
            .with_delimiter(COMMA)
            .with_escape_char(DOUBLE_QUOTE_CHAR)
            .with_ignore_empty_lines(false)
            .with_quote_char(DOUBLE_QUOTE_CHAR)
            .with_record_separator_str("\n")
            .with_null_string("")
            .with_quote_mode(QuoteMode::ALL_NON_NULL)
    }

    /// PostgreSQL text format.
    pub fn postgresql_text() -> CSVFormat {
        CSVFormat::default()
            .with_delimiter(TAB)
            .with_escape_char(DOUBLE_QUOTE_CHAR)
            .with_ignore_empty_lines(false)
            .with_quote_char(DOUBLE_QUOTE_CHAR)
            .with_record_separator_str("\n")
            .with_null_string("\\N")
            .with_quote_mode(QuoteMode::ALL_NON_NULL)
    }

    /// RFC 4180 format: same as DEFAULT but does not ignore empty lines.
    pub fn rfc4180() -> CSVFormat {
        CSVFormat::default().with_ignore_empty_lines(false)
    }

    /// Tab-delimited format.
    pub fn tdf() -> CSVFormat {
        CSVFormat::default()
            .with_delimiter(TAB)
            .with_ignore_surrounding_spaces(true)
    }

    // -----------------------------------------------------------------------
    // Factory
    // -----------------------------------------------------------------------

    /// Creates a new CSV format with the given delimiter.
    pub fn new_format(delimiter: char) -> CSVFormat {
        CSVFormat {
            delimiter,
            quote_char: None,
            quote_mode: None,
            comment_marker: None,
            escape: None,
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

    /// Returns the predefined format with the given name.
    pub fn value_of(format: &str) -> Result<CSVFormat> {
        match format {
            "Default" => Ok(CSVFormat::default()),
            "Excel" => Ok(CSVFormat::excel()),
            "InformixUnload" => Ok(CSVFormat::informix_unload()),
            "InformixUnloadCsv" => Ok(CSVFormat::informix_unload_csv()),
            "MySQL" => Ok(CSVFormat::mysql()),
            "PostgreSQLCsv" => Ok(CSVFormat::postgresql_csv()),
            "PostgreSQLText" => Ok(CSVFormat::postgresql_text()),
            "RFC4180" => Ok(CSVFormat::rfc4180()),
            "TDF" => Ok(CSVFormat::tdf()),
            _ => Err(CsvError::InvalidFormat(format!("Unknown format: {}", format))),
        }
    }

    // -----------------------------------------------------------------------
    // Getters
    // -----------------------------------------------------------------------

    pub fn get_allow_missing_column_names(&self) -> bool { self.allow_missing_column_names }
    pub fn get_auto_flush(&self) -> bool { self.auto_flush }
    pub fn get_comment_marker(&self) -> Option<char> { self.comment_marker }
    pub fn get_delimiter(&self) -> char { self.delimiter }
    pub fn get_escape_character(&self) -> Option<char> { self.escape }
    pub fn get_header(&self) -> Option<&[String]> { self.header.as_deref() }
    pub fn get_header_comments(&self) -> Option<&[String]> { self.header_comments.as_deref() }
    pub fn get_ignore_empty_lines(&self) -> bool { self.ignore_empty_lines }
    pub fn get_ignore_header_case(&self) -> bool { self.ignore_header_case }
    pub fn get_ignore_surrounding_spaces(&self) -> bool { self.ignore_surrounding_spaces }
    pub fn get_null_string(&self) -> Option<&str> { self.null_string.as_deref() }
    pub fn get_quote_character(&self) -> Option<char> { self.quote_char }
    pub fn get_quote_mode(&self) -> Option<QuoteMode> { self.quote_mode }
    pub fn get_record_separator(&self) -> Option<&str> { self.record_separator.as_deref() }
    pub fn get_skip_header_record(&self) -> bool { self.skip_header_record }
    pub fn get_trailing_delimiter(&self) -> bool { self.trailing_delimiter }
    pub fn get_trim(&self) -> bool { self.trim }

    pub fn is_comment_marker_set(&self) -> bool { self.comment_marker.is_some() }
    pub fn is_escape_character_set(&self) -> bool { self.escape.is_some() }
    pub fn is_mutable_records(&self) -> bool { self.mutable_records }
    pub fn is_null_string_set(&self) -> bool { self.null_string.is_some() }
    pub fn is_quote_character_set(&self) -> bool { self.quote_char.is_some() }

    // -----------------------------------------------------------------------
    // Parsing / printing
    // -----------------------------------------------------------------------

    /// Parses the given reader using this format.
    pub fn parse<R: Read>(&self, reader: R) -> Result<CSVParser<R>> {
        CSVParser::new(reader, self.clone(), 0, 0)
    }

    /// Returns a new `CSVPrinter` that writes to `out` using this format.
    pub fn print<W: Write>(&self, out: W) -> Result<CSVPrinter<W>> {
        CSVPrinter::new(out, self.clone())
    }

    /// Returns a new `CSVPrinter` writing to a `Vec<u8>`.
    pub fn printer(&self) -> Result<CSVPrinter<Vec<u8>>> {
        CSVPrinter::new(Vec::new(), self.clone())
    }

    /// Prints a single string value to `out`, quoting as necessary.
    /// This is the non-null string variant; null handling is in CSVPrinter.
    pub fn print_value<W: Write>(&self, value: &str, out: &mut W, new_record: bool) -> io::Result<()> {
        let trimmed: &str;
        let owned: String;
        let s = if self.trim {
            owned = value.trim().to_string();
            trimmed = &owned;
            trimmed
        } else {
            value
        };
        self.print_inner(s, out, new_record)
    }

    /// Prints a potentially-null value to `out`.
    /// Null is handled per nullString and quoteMode.
    pub fn print_value_opt<W: Write>(&self, value: Option<&str>, out: &mut W, new_record: bool) -> io::Result<()> {
        match value {
            None => {
                // null handling
                let char_seq: String = match &self.null_string {
                    None => String::new(),
                    Some(ns) => {
                        if self.quote_mode == Some(QuoteMode::ALL) {
                            if let Some(qc) = self.quote_char {
                                format!("{}{}{}", qc, ns, qc)
                            } else {
                                ns.clone()
                            }
                        } else {
                            ns.clone()
                        }
                    }
                };
                let s = if self.trim { char_seq.trim().to_string() } else { char_seq };
                // for null, write delimiter then raw value (no quoting/escaping)
                if !new_record {
                    out.write_all(&[self.delimiter as u8])?;
                }
                out.write_all(s.as_bytes())
            }
            Some(v) => self.print_value(v, out, new_record),
        }
    }

    /// Internal: writes delimiter (if not new record) then the value with appropriate quoting/escaping.
    fn print_inner<W: Write>(&self, value: &str, out: &mut W, new_record: bool) -> io::Result<()> {
        if !new_record {
            write!(out, "{}", self.delimiter)?;
        }
        if self.quote_char.is_some() {
            self.print_and_quote(value, out, new_record)?;
        } else if self.escape.is_some() {
            self.print_and_escape(value, out)?;
        } else {
            out.write_all(value.as_bytes())?;
        }
        Ok(())
    }

    /// Escaping mode: escape LF, CR, delimiter, and escape char.
    fn print_and_escape<W: Write>(&self, value: &str, out: &mut W) -> io::Result<()> {
        let escape = self.escape.unwrap();
        let delim = self.delimiter;
        let chars: Vec<char> = value.chars().collect();
        let mut start = 0usize;
        let mut pos = 0usize;

        while pos < chars.len() {
            let c = chars[pos];
            if c == CR || c == LF || c == delim || c == escape {
                // write segment up to here
                if pos > start {
                    let seg: String = chars[start..pos].iter().collect();
                    out.write_all(seg.as_bytes())?;
                }
                let escaped = if c == LF { 'n' } else if c == CR { 'r' } else { c };
                write!(out, "{}{}", escape, escaped)?;
                start = pos + 1;
            }
            pos += 1;
        }
        // write last segment
        if pos > start {
            let seg: String = chars[start..pos].iter().collect();
            out.write_all(seg.as_bytes())?;
        }
        Ok(())
    }

    /// Quoting mode: quote the value per the current QuoteMode.
    fn print_and_quote<W: Write>(&self, value: &str, out: &mut W, new_record: bool) -> io::Result<()> {
        let quote_char = self.quote_char.unwrap();
        let delim = self.delimiter;
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();

        let quote_mode = self.quote_mode.unwrap_or(QuoteMode::MINIMAL);

        let mut do_quote = match quote_mode {
            QuoteMode::ALL | QuoteMode::ALL_NON_NULL => true,
            QuoteMode::NON_NUMERIC => true, // all strings are non-numeric in Rust port
            QuoteMode::NONE => {
                // delegate to escape
                self.print_and_escape(value, out)?;
                return Ok(());
            }
            QuoteMode::MINIMAL => {
                if len == 0 {
                    new_record
                } else {
                    let first = chars[0];
                    if (first as u32) <= (COMMENT as u32) {
                        true
                    } else {
                        let mut found = false;
                        for &c in &chars {
                            if c == LF || c == CR || c == quote_char || c == delim {
                                found = true;
                                break;
                            }
                        }
                        if !found && len > 0 {
                            let last = chars[len - 1];
                            if (last as u32) <= (SP as u32) {
                                found = true;
                            }
                        }
                        found
                    }
                }
            }
        };

        if !do_quote {
            // write raw
            out.write_all(value.as_bytes())?;
            return Ok(());
        }

        // write opening quote
        write!(out, "{}", quote_char)?;

        // scan and double any embedded quote chars
        let mut start = 0usize;
        let mut pos = 0usize;
        while pos < len {
            let c = chars[pos];
            if c == quote_char {
                // write up to and including this quote char (doubled)
                let seg: String = chars[start..pos + 1].iter().collect();
                out.write_all(seg.as_bytes())?;
                // start on current pos so it gets written again
                start = pos;
            }
            pos += 1;
        }
        // write last segment
        let seg: String = chars[start..pos].iter().collect();
        out.write_all(seg.as_bytes())?;

        // write closing quote
        write!(out, "{}", quote_char)?;

        Ok(())
    }

    /// Prints a record separator to `out`.
    pub fn println<W: Write>(&self, out: &mut W) -> io::Result<()> {
        if self.trailing_delimiter {
            write!(out, "{}", self.delimiter)?;
        }
        if let Some(ref sep) = self.record_separator {
            out.write_all(sep.as_bytes())?;
        }
        Ok(())
    }

    /// Prints a complete record (including line terminator) to `out`.
    pub fn print_record<W: Write>(&self, out: &mut W, values: &[&str]) -> io::Result<()> {
        for (i, value) in values.iter().enumerate() {
            self.print_value(value, out, i == 0)?;
        }
        self.println(out)?;
        Ok(())
    }

    /// Formats the given values as a single CSV line (trimmed, no record separator).
    pub fn format(&self, values: &[&str]) -> Result<String> {
        let mut out = Vec::new();
        for (i, value) in values.iter().enumerate() {
            self.print_value(value, &mut out, i == 0)
                .map_err(CsvError::Io)?;
        }
        self.println(&mut out).map_err(CsvError::Io)?;
        let s = String::from_utf8(out)
            .map_err(|e| CsvError::Parse(e.to_string()))?;
        Ok(s.trim().to_string())
    }

    // -----------------------------------------------------------------------
    // Validation
    // -----------------------------------------------------------------------

    /// Validates this format, returning an error if it is invalid.
    pub fn validate(&self) -> Result<()> {
        if is_line_break(self.delimiter) {
            return Err(CsvError::InvalidFormat(
                "The delimiter cannot be a line break".to_string(),
            ));
        }

        if let Some(qc) = self.quote_char {
            if self.delimiter == qc {
                return Err(CsvError::InvalidFormat(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    qc
                )));
            }
        }

        if let Some(esc) = self.escape {
            if self.delimiter == esc {
                return Err(CsvError::InvalidFormat(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    esc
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

        if let (Some(qc), Some(cm)) = (self.quote_char, self.comment_marker) {
            if qc == cm {
                return Err(CsvError::InvalidFormat(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    cm
                )));
            }
        }

        if let (Some(esc), Some(cm)) = (self.escape, self.comment_marker) {
            if esc == cm {
                return Err(CsvError::InvalidFormat(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    cm
                )));
            }
        }

        if self.escape.is_none() && self.quote_mode == Some(QuoteMode::NONE) {
            return Err(CsvError::InvalidFormat(
                "No quotes mode set but no escape character is set".to_string(),
            ));
        }

        if let Some(ref header) = self.header {
            let mut dup_check: HashSet<&str> = HashSet::new();
            for hdr in header {
                if !dup_check.insert(hdr.as_str()) {
                    let arr = format!(
                        "[{}]",
                        header
                            .iter()
                            .map(|s| s.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    return Err(CsvError::InvalidFormat(format!(
                        "The header contains a duplicate entry: '{}' in {}",
                        hdr, arr
                    )));
                }
            }
        }

        Ok(())
    }

    // -----------------------------------------------------------------------
    // Builder (with_* methods)
    // -----------------------------------------------------------------------

    pub fn with_allow_missing_column_names_default(self) -> CSVFormat {
        self.with_allow_missing_column_names(true)
    }

    pub fn with_allow_missing_column_names(mut self, allow: bool) -> CSVFormat {
        self.allow_missing_column_names = allow; self
    }

    pub fn with_auto_flush(mut self, auto_flush: bool) -> CSVFormat {
        self.auto_flush = auto_flush; self
    }

    pub fn with_comment_marker(mut self, comment: char) -> CSVFormat {
        if is_line_break(comment) {
            panic!("The comment start marker character cannot be a line break");
        }
        self.comment_marker = Some(comment); self
    }

    pub fn with_comment_marker_opt(mut self, comment: Option<char>) -> CSVFormat {
        if let Some(c) = comment {
            if is_line_break(c) {
                panic!("The comment start marker character cannot be a line break");
            }
        }
        self.comment_marker = comment; self
    }

    pub fn with_delimiter(mut self, delimiter: char) -> CSVFormat {
        if is_line_break(delimiter) {
            panic!("The delimiter cannot be a line break");
        }
        self.delimiter = delimiter; self
    }

    pub fn with_escape_char(mut self, escape: char) -> CSVFormat {
        if is_line_break(escape) {
            panic!("The escape character cannot be a line break");
        }
        self.escape = Some(escape); self
    }

    pub fn with_escape(mut self, escape: Option<char>) -> CSVFormat {
        if let Some(e) = escape {
            if is_line_break(e) {
                panic!("The escape character cannot be a line break");
            }
        }
        self.escape = escape; self
    }

    pub fn with_first_record_as_header(self) -> CSVFormat {
        self.with_header(vec![]).with_skip_header_record(true)
    }

    pub fn with_header_enum(mut self, names: Vec<String>) -> CSVFormat {
        self.header = Some(names); self
    }

    pub fn with_header(mut self, header: Vec<String>) -> CSVFormat {
        self.header = Some(header); self
    }

    pub fn with_header_comments(mut self, comments: Vec<String>) -> CSVFormat {
        self.header_comments = Some(comments); self
    }

    pub fn with_ignore_empty_lines_default(self) -> CSVFormat {
        self.with_ignore_empty_lines(true)
    }

    pub fn with_ignore_empty_lines(mut self, ignore: bool) -> CSVFormat {
        self.ignore_empty_lines = ignore; self
    }

    pub fn with_ignore_header_case_default(self) -> CSVFormat {
        self.with_ignore_header_case(true)
    }

    pub fn with_ignore_header_case(mut self, ignore: bool) -> CSVFormat {
        self.ignore_header_case = ignore; self
    }

    pub fn with_ignore_surrounding_spaces_default(self) -> CSVFormat {
        self.with_ignore_surrounding_spaces(true)
    }

    pub fn with_ignore_surrounding_spaces(mut self, ignore: bool) -> CSVFormat {
        self.ignore_surrounding_spaces = ignore; self
    }

    pub fn with_mutable_records(mut self, mutable: bool) -> CSVFormat {
        self.mutable_records = mutable; self
    }

    pub fn with_null_string(mut self, null_string: &str) -> CSVFormat {
        self.null_string = Some(null_string.to_string()); self
    }

    pub fn with_quote(mut self, quote: Option<char>) -> CSVFormat {
        if let Some(q) = quote {
            if is_line_break(q) {
                panic!("The quoteChar cannot be a line break");
            }
        }
        self.quote_char = quote; self
    }

    pub fn with_quote_char(mut self, quote: char) -> CSVFormat {
        if is_line_break(quote) {
            panic!("The quoteChar cannot be a line break");
        }
        self.quote_char = Some(quote); self
    }

    pub fn with_quote_mode(mut self, mode: QuoteMode) -> CSVFormat {
        self.quote_mode = Some(mode); self
    }

    pub fn with_record_separator(mut self, sep: char) -> CSVFormat {
        self.record_separator = Some(sep.to_string()); self
    }

    pub fn with_record_separator_str(mut self, sep: &str) -> CSVFormat {
        self.record_separator = Some(sep.to_string()); self
    }

    pub fn with_skip_header_record_default(self) -> CSVFormat {
        self.with_skip_header_record(true)
    }

    pub fn with_skip_header_record(mut self, skip: bool) -> CSVFormat {
        self.skip_header_record = skip; self
    }

    pub fn with_system_record_separator(mut self) -> CSVFormat {
        self.record_separator = Some(std::env::var("line.separator").unwrap_or_else(|_| "\n".to_string()));
        self
    }

    pub fn with_trailing_delimiter_default(self) -> CSVFormat {
        self.with_trailing_delimiter(true)
    }

    pub fn with_trailing_delimiter(mut self, trailing: bool) -> CSVFormat {
        self.trailing_delimiter = trailing; self
    }

    pub fn with_trim_default(self) -> CSVFormat {
        self.with_trim(true)
    }

    pub fn with_trim(mut self, trim: bool) -> CSVFormat {
        self.trim = trim; self
    }

    // Legacy const fn for const context use
    pub const fn default_format() -> CSVFormat {
        CSVFormat {
            delimiter: COMMA,
            quote_char: Some(DOUBLE_QUOTE_CHAR),
            quote_mode: None,
            comment_marker: None,
            escape: None,
            ignore_surrounding_spaces: false,
            ignore_empty_lines: true,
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
            let arr = format!(
                "[{}]",
                hc.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
            );
            write!(f, " HeaderComments:{}", arr)?;
        }
        if let Some(ref h) = self.header {
            let arr = format!(
                "[{}]",
                h.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
            );
            write!(f, " Header:{}", arr)?;
        }
        Ok(())
    }
}
