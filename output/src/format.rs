// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! Specifies the format of a CSV file and parses/prints input.
//!
//! Ported from `org.apache.commons.csv.CSVFormat`.

use std::io::{self, Read, Write};
use crate::constants::*;
use crate::quote_mode::QuoteMode;
use crate::parser::CSVParser;
use crate::printer::CSVPrinter;
use crate::Result;

/// Specifies the format of a CSV file.
///
/// Instances are immutable; use `with_*` methods to create modified copies.
#[derive(Debug, Clone, PartialEq)]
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
    // -----------------------------------------------------------------------
    // Predefined formats
    // -----------------------------------------------------------------------

    /// Default CSV format: comma delimiter, double-quote, CRLF record separator,
    /// ignoring empty lines.
    pub const fn default_format() -> CSVFormat {
        CSVFormat {
            delimiter: COMMA,
            quote_char: Some(DOUBLE_QUOTE_CHAR),
            quote_mode: None,
            comment_marker: None,
            escape: None,
            ignore_surrounding_spaces: false,
            ignore_empty_lines: true,
            record_separator: None, // set at runtime due to const limitations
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

    /// Excel CSV format: same as DEFAULT but allows missing column names.
    pub fn excel() -> CSVFormat {
        CSVFormat::default().with_allow_missing_column_names(true)
    }

    /// INFORMIX_UNLOAD format: pipe delimiter, backslash escape, LF separator.
    pub fn informix_unload() -> CSVFormat {
        CSVFormat::default()
            .with_delimiter(PIPE)
            .with_escape_char(BACKSLASH)
            .with_quote(None)
            .with_record_separator_str("\n")
    }

    /// INFORMIX_UNLOAD_CSV format: pipe delimiter, double-quote, LF separator.
    pub fn informix_unload_csv() -> CSVFormat {
        CSVFormat::default()
            .with_delimiter(PIPE)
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
            .with_null_string("")
            .with_quote(Some(DOUBLE_QUOTE_CHAR))
            .with_quote_mode(QuoteMode::ALL_NON_NULL)
            .with_record_separator_str("\n")
    }

    /// PostgreSQL text format.
    pub fn postgresql_text() -> CSVFormat {
        CSVFormat::default()
            .with_delimiter(TAB)
            .with_escape_char(BACKSLASH)
            .with_ignore_empty_lines(false)
            .with_null_string("\\N")
            .with_quote(None)
            .with_quote_mode(QuoteMode::ALL_NON_NULL)
            .with_record_separator_str("\n")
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
    ///
    /// # Errors
    /// Returns an error if the name is unknown.
    pub fn value_of(format: &str) -> Result<CSVFormat> {
        unimplemented!()
    }

    // -----------------------------------------------------------------------
    // Getters
    // -----------------------------------------------------------------------

    /// Returns `true` if missing column names are allowed.
    pub fn get_allow_missing_column_names(&self) -> bool { self.allow_missing_column_names }

    /// Returns `true` if the printer should auto-flush after each record.
    pub fn get_auto_flush(&self) -> bool { self.auto_flush }

    /// Returns the comment marker character, or `None`.
    pub fn get_comment_marker(&self) -> Option<char> { self.comment_marker }

    /// Returns the delimiter character.
    pub fn get_delimiter(&self) -> char { self.delimiter }

    /// Returns the escape character, or `None`.
    pub fn get_escape_character(&self) -> Option<char> { self.escape }

    /// Returns the header array, or `None`.
    pub fn get_header(&self) -> Option<&[String]> { self.header.as_deref() }

    /// Returns the header comments, or `None`.
    pub fn get_header_comments(&self) -> Option<&[String]> { self.header_comments.as_deref() }

    /// Returns `true` if empty lines are ignored.
    pub fn get_ignore_empty_lines(&self) -> bool { self.ignore_empty_lines }

    /// Returns `true` if header case is ignored.
    pub fn get_ignore_header_case(&self) -> bool { self.ignore_header_case }

    /// Returns `true` if surrounding spaces are ignored.
    pub fn get_ignore_surrounding_spaces(&self) -> bool { self.ignore_surrounding_spaces }

    /// Returns the null string, or `None`.
    pub fn get_null_string(&self) -> Option<&str> { self.null_string.as_deref() }

    /// Returns the quote character, or `None`.
    pub fn get_quote_character(&self) -> Option<char> { self.quote_char }

    /// Returns the quote mode, or `None`.
    pub fn get_quote_mode(&self) -> Option<QuoteMode> { self.quote_mode }

    /// Returns the record separator string, or `None`.
    pub fn get_record_separator(&self) -> Option<&str> { self.record_separator.as_deref() }

    /// Returns `true` if the first record is used as a header.
    pub fn get_skip_header_record(&self) -> bool { self.skip_header_record }

    /// Returns `true` if a trailing delimiter is appended.
    pub fn get_trailing_delimiter(&self) -> bool { self.trailing_delimiter }

    /// Returns `true` if values are trimmed.
    pub fn get_trim(&self) -> bool { self.trim }

    /// Returns `true` if a comment marker is set.
    pub fn is_comment_marker_set(&self) -> bool { self.comment_marker.is_some() }

    /// Returns `true` if an escape character is set.
    pub fn is_escape_character_set(&self) -> bool { self.escape.is_some() }

    /// Returns `true` if mutable records are produced.
    pub fn is_mutable_records(&self) -> bool { self.mutable_records }

    /// Returns `true` if a null string is set.
    pub fn is_null_string_set(&self) -> bool { self.null_string.is_some() }

    /// Returns `true` if a quote character is set.
    pub fn is_quote_character_set(&self) -> bool { self.quote_char.is_some() }

    // -----------------------------------------------------------------------
    // Parsing / printing
    // -----------------------------------------------------------------------

    /// Parses the given reader using this format.
    pub fn parse<R: Read>(&self, reader: R) -> Result<CSVParser<R>> {
        unimplemented!()
    }

    /// Returns a new `CSVPrinter` that writes to `out` using this format.
    pub fn print<W: Write>(&self, out: W) -> Result<CSVPrinter<W>> {
        unimplemented!()
    }

    /// Prints a single value to `out`, quoting as necessary.
    pub fn print_value<W: Write>(&self, value: &str, out: &mut W, new_record: bool) -> io::Result<()> {
        unimplemented!()
    }

    /// Returns a new `CSVPrinter` writing to a `String`.
    pub fn printer(&self) -> Result<CSVPrinter<Vec<u8>>> {
        unimplemented!()
    }

    /// Prints a record separator to `out`.
    pub fn println<W: Write>(&self, out: &mut W) -> io::Result<()> {
        unimplemented!()
    }

    /// Prints a complete record (including line terminator) to `out`.
    pub fn print_record<W: Write>(&self, out: &mut W, values: &[&str]) -> io::Result<()> {
        unimplemented!()
    }

    /// Formats the given values as a single CSV line (no terminator).
    pub fn format(&self, values: &[&str]) -> Result<String> {
        unimplemented!()
    }

    // -----------------------------------------------------------------------
    // Validation
    // -----------------------------------------------------------------------

    /// Validates this format, returning an error if it is invalid.
    pub fn validate(&self) -> Result<()> {
        unimplemented!()
    }

    // -----------------------------------------------------------------------
    // Builder (with_* methods)
    // -----------------------------------------------------------------------

    /// Returns a copy with `allowMissingColumnNames` set to `true`.
    pub fn with_allow_missing_column_names_default(self) -> CSVFormat {
        self.with_allow_missing_column_names(true)
    }

    /// Returns a copy with `allowMissingColumnNames` set.
    pub fn with_allow_missing_column_names(mut self, allow: bool) -> CSVFormat {
        self.allow_missing_column_names = allow; self
    }

    /// Returns a copy with `autoFlush` set.
    pub fn with_auto_flush(mut self, auto_flush: bool) -> CSVFormat {
        self.auto_flush = auto_flush; self
    }

    /// Returns a copy with the comment marker set.
    pub fn with_comment_marker(mut self, comment: char) -> CSVFormat {
        self.comment_marker = Some(comment); self
    }

    /// Returns a copy with the comment marker set (nullable).
    pub fn with_comment_marker_opt(mut self, comment: Option<char>) -> CSVFormat {
        self.comment_marker = comment; self
    }

    /// Returns a copy with the delimiter set.
    pub fn with_delimiter(mut self, delimiter: char) -> CSVFormat {
        self.delimiter = delimiter; self
    }

    /// Returns a copy with the escape character set.
    pub fn with_escape_char(mut self, escape: char) -> CSVFormat {
        self.escape = Some(escape); self
    }

    /// Returns a copy with the escape character set (nullable).
    pub fn with_escape(mut self, escape: Option<char>) -> CSVFormat {
        self.escape = escape; self
    }

    /// Returns a copy with `skipHeaderRecord` set to `true`.
    pub fn with_first_record_as_header(self) -> CSVFormat {
        self.with_skip_header_record(true)
    }

    /// Returns a copy with the header set from an enum's variant names.
    pub fn with_header_enum(mut self, names: Vec<String>) -> CSVFormat {
        self.header = Some(names); self
    }

    /// Returns a copy with the header set.
    pub fn with_header(mut self, header: Vec<String>) -> CSVFormat {
        self.header = Some(header); self
    }

    /// Returns a copy with header comments set.
    pub fn with_header_comments(mut self, comments: Vec<String>) -> CSVFormat {
        self.header_comments = Some(comments); self
    }

    /// Returns a copy with `ignoreEmptyLines` set to `true`.
    pub fn with_ignore_empty_lines_default(self) -> CSVFormat {
        self.with_ignore_empty_lines(true)
    }

    /// Returns a copy with `ignoreEmptyLines` set.
    pub fn with_ignore_empty_lines(mut self, ignore: bool) -> CSVFormat {
        self.ignore_empty_lines = ignore; self
    }

    /// Returns a copy with `ignoreHeaderCase` set to `true`.
    pub fn with_ignore_header_case_default(self) -> CSVFormat {
        self.with_ignore_header_case(true)
    }

    /// Returns a copy with `ignoreHeaderCase` set.
    pub fn with_ignore_header_case(mut self, ignore: bool) -> CSVFormat {
        self.ignore_header_case = ignore; self
    }

    /// Returns a copy with `ignoreSurroundingSpaces` set to `true`.
    pub fn with_ignore_surrounding_spaces_default(self) -> CSVFormat {
        self.with_ignore_surrounding_spaces(true)
    }

    /// Returns a copy with `ignoreSurroundingSpaces` set.
    pub fn with_ignore_surrounding_spaces(mut self, ignore: bool) -> CSVFormat {
        self.ignore_surrounding_spaces = ignore; self
    }

    /// Returns a copy with `mutableRecords` set.
    pub fn with_mutable_records(mut self, mutable: bool) -> CSVFormat {
        self.mutable_records = mutable; self
    }

    /// Returns a copy with the null string set.
    pub fn with_null_string(mut self, null_string: &str) -> CSVFormat {
        self.null_string = Some(null_string.to_string()); self
    }

    /// Returns a copy with the quote character set.
    pub fn with_quote(mut self, quote: Option<char>) -> CSVFormat {
        self.quote_char = quote; self
    }

    /// Returns a copy with the quote character set (char variant).
    pub fn with_quote_char(mut self, quote: char) -> CSVFormat {
        self.quote_char = Some(quote); self
    }

    /// Returns a copy with the quote mode set.
    pub fn with_quote_mode(mut self, mode: QuoteMode) -> CSVFormat {
        self.quote_mode = Some(mode); self
    }

    /// Returns a copy with the record separator set (char variant).
    pub fn with_record_separator(mut self, sep: char) -> CSVFormat {
        self.record_separator = Some(sep.to_string()); self
    }

    /// Returns a copy with the record separator set (string variant).
    pub fn with_record_separator_str(mut self, sep: &str) -> CSVFormat {
        self.record_separator = Some(sep.to_string()); self
    }

    /// Returns a copy with `skipHeaderRecord` set to `true`.
    pub fn with_skip_header_record_default(self) -> CSVFormat {
        self.with_skip_header_record(true)
    }

    /// Returns a copy with `skipHeaderRecord` set.
    pub fn with_skip_header_record(mut self, skip: bool) -> CSVFormat {
        self.skip_header_record = skip; self
    }

    /// Returns a copy with the system record separator.
    pub fn with_system_record_separator(mut self) -> CSVFormat {
        self.record_separator = Some(std::env::var("line.separator").unwrap_or_else(|_| "\n".to_string()));
        self
    }

    /// Returns a copy with `trailingDelimiter` set to `true`.
    pub fn with_trailing_delimiter_default(self) -> CSVFormat {
        self.with_trailing_delimiter(true)
    }

    /// Returns a copy with `trailingDelimiter` set.
    pub fn with_trailing_delimiter(mut self, trailing: bool) -> CSVFormat {
        self.trailing_delimiter = trailing; self
    }

    /// Returns a copy with `trim` set to `true`.
    pub fn with_trim_default(self) -> CSVFormat {
        self.with_trim(true)
    }

    /// Returns a copy with `trim` set.
    pub fn with_trim(mut self, trim: bool) -> CSVFormat {
        self.trim = trim; self
    }
}

impl std::fmt::Display for CSVFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        unimplemented!()
    }
}
