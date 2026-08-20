//! Port of CSVParser.java — record assembly, header initialisation, iteration.

use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;

use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::lexer::Lexer;
use crate::reader::ExtendedBufferedReader;
use crate::record::CsvRecord;
use crate::token::{Token, TokenType};
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::quote_mode::QuoteMode;

// ── Parser ────────────────────────────────────────────────────────────────────

/// CSV parser (port of CSVParser.java).
///
/// Constructed from an [`ExtendedBufferedReader`] (or anything implementing
/// `Read`) and a [`CsvFormat`].  Call [`CsvParser::next_record`] to advance
/// record-by-record, use the standard [`Iterator`] impl, or collect all
/// records with [`CsvParser::get_records`].
pub struct CsvParser {
    format: CsvFormat,
    lexer: Lexer,

    /// Shared header map (column-name → 0-based index) wrapped in `Arc` so
    /// every produced [`CsvRecord`] can hold a cheap clone of the same map.
    /// `None` when the format has no header specification.
    header_map: Option<Arc<HashMap<String, usize>>>,

    /// Column names in column order (excludes null/blank column names).
    header_names: Vec<String>,

    /// Comment that appeared before the header record.
    header_comment: Option<String>,

    /// Comment that appeared after the last data record (set once EOF is seen).
    trailer_comment: Option<String>,

    /// 1-based record counter; 0 before any record has been returned.
    record_number: i64,

    character_offset: i64,
    byte_offset: i64,

    /// Reused token to avoid per-field heap allocations.
    reusable_token: Token,

    /// Field accumulator for the record currently being assembled.
    record_list: Vec<Option<String>>,
}

impl CsvParser {
    // ── Construction ──────────────────────────────────────────────────────────

    /// Creates a parser from a `Box<dyn Read>` and a format.
    ///
    /// Calls `format.validate()` first; then runs header initialisation (which
    /// may consume the first row from the stream).
    pub fn new(reader: Box<dyn Read + 'static>, format: CsvFormat) -> Result<Self, CsvError> {
        format.validate()?;
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(&format, ebr);
        let mut parser = CsvParser {
            format,
            lexer,
            header_map: None,
            header_names: Vec::new(),
            header_comment: None,
            trailer_comment: None,
            record_number: 0,
            character_offset: 0,
            byte_offset: 0,
            reusable_token: Token::new(),
            record_list: Vec::new(),
        };
        let initial_record_number = parser.record_number;
        parser.initialize_headers()?;
        parser.record_number = initial_record_number;
        Ok(parser)
    }

    /// Creates a parser from a string slice (convenience for the driver).
    pub fn from_str(input: &str, format: CsvFormat) -> Result<Self, CsvError> {
        format.validate()?;
        let ebr = ExtendedBufferedReader::from_str(input);
        let lexer = Lexer::new(&format, ebr);
        let mut parser = CsvParser {
            format,
            lexer,
            header_map: None,
            header_names: Vec::new(),
            header_comment: None,
            trailer_comment: None,
            record_number: 0,
            character_offset: 0,
            byte_offset: 0,
            reusable_token: Token::new(),
            record_list: Vec::new(),
        };
        let initial_record_number = parser.record_number;
        parser.initialize_headers()?;
        parser.record_number = initial_record_number;
        Ok(parser)
    }

    /// Creates a parser with explicit character/record-number offsets (for
    /// mid-stream resumption — mirrors the deprecated Java constructor).
    pub fn with_offsets<R: Read + 'static>(
        reader: R,
        format: CsvFormat,
        character_offset: i64,
        record_number: i64,
    ) -> Result<Self, CsvError> {
        format.validate()?;
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(&format, ebr);
        let mut parser = CsvParser {
            format,
            lexer,
            header_map: None,
            header_names: Vec::new(),
            header_comment: None,
            trailer_comment: None,
            record_number: record_number - 1,
            character_offset,
            byte_offset: character_offset,
            reusable_token: Token::new(),
            record_list: Vec::new(),
        };
        let initial_record_number = parser.record_number;
        parser.initialize_headers()?;
        parser.record_number = initial_record_number;
        Ok(parser)
    }

    // ── Public accessors ──────────────────────────────────────────────────────

    /// Current line number in the source stream (1-based).
    pub fn get_current_line_number(&self) -> i64 {
        self.lexer.get_current_line_number()
    }

    /// First end-of-line sequence encountered in the source.
    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.lexer.get_first_eol()
    }

    /// Comment text that appeared before the header record, if any.
    pub fn get_header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Returns a *copy* of the header map (name → 0-based index), or `None` if
    /// no header was configured.
    pub fn get_header_map(&self) -> Option<HashMap<String, usize>> {
        self.header_map.as_ref().map(|arc| {
            arc.iter().map(|(k, v)| (k.clone(), *v)).collect()
        })
    }

    /// Returns the raw shared `Arc` to the header map (used by [`CsvRecord`]).
    pub fn get_header_map_raw(&self) -> Option<Arc<HashMap<String, usize>>> {
        self.header_map.as_ref().map(Arc::clone)
    }

    /// Read-only list of header names in column order.
    pub fn get_header_names(&self) -> &[String] {
        &self.header_names
    }

    /// The most-recently assigned record number (0 before first record).
    pub fn get_record_number(&self) -> i64 {
        self.record_number
    }

    /// Comment text after the last data record (only available after EOF).
    pub fn get_trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Whether the underlying lexer has been closed.
    pub fn is_closed(&self) -> bool {
        self.lexer.is_closed()
    }

    /// Closes the underlying reader.
    pub fn close(&mut self) {
        self.lexer.close();
    }

    // ── Record reading ────────────────────────────────────────────────────────

    /// Parses and returns the next record from the stream, or `None` at EOF.
    ///
    /// Exact port of `CSVParser.nextRecord()`.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        self.record_list.clear();
        let mut comment_buf: Option<String> = None;
        let start_char_position =
            self.lexer.get_character_position() + self.character_offset;

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;

            match self.reusable_token.token_type {
                TokenType::Token => {
                    self.add_record_value(false);
                }
                TokenType::EoRecord => {
                    self.add_record_value(true);
                }
                TokenType::Eof => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    } else if let Some(cb) = comment_buf.take() {
                        self.trailer_comment = Some(cb);
                    }
                }
                TokenType::Invalid => {
                    return Err(CsvError::Csv(format!(
                        "(line {}) invalid parse sequence",
                        self.get_current_line_number()
                    )));
                }
                TokenType::Comment => {
                    match comment_buf {
                        None => {
                            comment_buf = Some(self.reusable_token.content.clone());
                        }
                        Some(ref mut cb) => {
                            cb.push('\n');
                            cb.push_str(&self.reusable_token.content);
                        }
                    }
                    // Signal to continue reading tokens.
                    self.reusable_token.token_type = TokenType::Token;
                }
            }

            if self.reusable_token.token_type != TokenType::Token {
                break;
            }
        }

        if self.record_list.is_empty() {
            return Ok(None);
        }

        self.record_number += 1;
        let values: Vec<Option<String>> = self.record_list.drain(..).collect();
        let header_map_ref = self.header_map.as_ref().map(Arc::clone);
        let record = CsvRecord::new(
            values,
            header_map_ref,
            comment_buf,
            self.record_number,
            start_char_position,
        );
        Ok(Some(record))
    }

    /// Collects all remaining records into a `Vec`.
    ///
    /// Respects `max_rows` (via `format.use_row()`).  Matches
    /// `CSVParser.getRecords()` (which uses `stream().collect()`).
    pub fn get_records(&mut self) -> Result<Vec<CsvRecord>, CsvError> {
        let mut records = Vec::new();
        let mut row_count: i64 = 0;
        loop {
            if !self.format.use_row(row_count + 1) {
                break;
            }
            match self.next_record()? {
                None => break,
                Some(r) => {
                    row_count += 1;
                    records.push(r);
                }
            }
        }
        Ok(records)
    }

    /// Returns a consuming iterator over records (respects `max_rows`).
    pub fn into_iter_records(self) -> CsvParserIter {
        CsvParserIter {
            parser: self,
            row_count: 0,
            done: false,
        }
    }

    // ── Internal helpers ──────────────────────────────────────────────────────

    /// Port of `CSVParser.addRecordValue(boolean lastRecord)`.
    fn add_record_value(&mut self, last_record: bool) {
        let raw = self.reusable_token.content.clone();
        let input: String = if self.format.get_trim() {
            raw.trim().to_string()
        } else {
            raw
        };
        // Drop the synthetic empty field produced by a trailing delimiter.
        if last_record
            && input.is_empty()
            && self.format.get_trailing_delimiter()
            && !self.reusable_token.is_quoted
        {
            return;
        }
        let is_quoted = self.reusable_token.is_quoted;
        let value = self.handle_null(input, is_quoted);
        self.record_list.push(value);
    }

    /// Port of `CSVParser.handleNull(String input)`.
    ///
    /// Rules (must match reference exactly):
    /// 1. Field text equals `null_string` → `None`, **unless** strict-quote
    ///    mode AND the field was quoted (keep as `Some`).
    /// 2. Strict-quote mode + no `null_string` + empty + unquoted → `None`.
    /// 3. Everything else → `Some(input)`.
    fn handle_null(&self, input: String, is_quoted: bool) -> Option<String> {
        let null_string = self.format.get_null_string();
        let strict = self.is_strict_quote_mode();

        if let Some(ns) = null_string {
            if input == ns {
                return if strict && is_quoted { Some(input) } else { None };
            }
        }
        // Second branch: strict, no null_string, empty, unquoted → null.
        if strict && null_string.is_none() && input.is_empty() && !is_quoted {
            return None;
        }
        Some(input)
    }

    /// True when the quote mode is `ALL_NON_NULL` or `NON_NUMERIC`.
    fn is_strict_quote_mode(&self) -> bool {
        matches!(
            self.format.get_quote_mode(),
            Some(QuoteMode::AllNonNull) | Some(QuoteMode::NonNumeric)
        )
    }

    // ── Header initialisation ─────────────────────────────────────────────────

    /// Exact port of `CSVParser.createHeaders()`.
    ///
    /// May read the first record from the stream (to discover file-defined
    /// headers or to skip the header row).  Populates `self.header_map` and
    /// `self.header_names`.
    fn initialize_headers(&mut self) -> Result<(), CsvError> {
        let format_header: Option<Vec<Option<String>>> = self.format.get_header();

        let format_header = match format_header {
            None => {
                // No header mode; leave header_map as None.
                return Ok(());
            }
            Some(h) => h,
        };

        let header_record: Option<Vec<Option<String>>>;

        if format_header.is_empty() {
            // ── Read header from the first line of the file ───────────────
            match self.next_record()? {
                None => {
                    header_record = None;
                }
                Some(rec) => {
                    self.header_comment = rec.comment().map(|s| s.to_string());
                    header_record = Some(rec.values().iter().cloned().collect());
                }
            }
        } else {
            // ── Explicit header supplied in the format ────────────────────
            if self.format.get_skip_header_record() {
                // Consume and discard the first data row (but capture its comment).
                if let Some(rec) = self.next_record()? {
                    self.header_comment = rec.comment().map(|s| s.to_string());
                }
            }
            header_record = Some(format_header);
        }

        // ── Build the name→index map ──────────────────────────────────────────
        let mut header_map: HashMap<String, usize> = HashMap::new();
        let mut header_names: Vec<String> = Vec::new();

        if let Some(record) = header_record {
            // Build a debug representation for error messages.
            let header_debug: Vec<&str> = record
                .iter()
                .map(|h| h.as_deref().unwrap_or(""))
                .collect();

            let mut observed_missing = false;

            for (i, header_opt) in record.iter().enumerate() {
                // Java isBlank: null, empty, or whitespace-only.
                let header_str: &str = header_opt.as_deref().unwrap_or("");
                let is_blank = header_opt.is_none() || header_str.trim().is_empty();

                if is_blank && !self.format.get_allow_missing_column_names() {
                    return Err(CsvError::IllegalArgument(format!(
                        "A header name is missing in {:?}",
                        header_debug
                    )));
                }

                // Determine the lookup key.
                let map_key: String = if self.format.get_ignore_header_case() {
                    header_str.to_lowercase()
                } else {
                    header_str.to_string()
                };

                // Check for duplicates.
                let contains_header = if is_blank {
                    observed_missing
                } else {
                    header_map.contains_key(&map_key)
                };

                let dup_mode = self.format.get_duplicate_header_mode();
                let duplicates_allowed = dup_mode == DuplicateHeaderMode::AllowAll;
                let empty_dups_allowed = dup_mode == DuplicateHeaderMode::AllowEmpty;

                if contains_header && !duplicates_allowed && !(is_blank && empty_dups_allowed) {
                    return Err(CsvError::IllegalArgument(format!(
                        "The header contains a duplicate name: {:?} in {:?}. \
                         If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                        header_str, header_debug
                    )));
                }

                observed_missing |= is_blank;

                // Only add non-null headers to the map.
                if header_opt.is_some() {
                    header_map.insert(map_key, i);
                    header_names.push(header_str.to_string());
                }
            }
        }

        self.header_map = Some(Arc::new(header_map));
        self.header_names = header_names;
        Ok(())
    }
}

// ── Iterator ──────────────────────────────────────────────────────────────────

/// Consuming iterator over [`CsvRecord`]s produced by a [`CsvParser`].
///
/// Respects `format.use_row()` (for `max_rows` enforcement).  Errors during
/// iteration are surfaced as `Err` items; the iterator stops after the first
/// error.
pub struct CsvParserIter {
    parser: CsvParser,
    row_count: i64,
    done: bool,
}

impl Iterator for CsvParserIter {
    type Item = Result<CsvRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        if !self.parser.format.use_row(self.row_count + 1) {
            self.done = true;
            return None;
        }
        match self.parser.next_record() {
            Err(e) => {
                self.done = true;
                Some(Err(e))
            }
            Ok(None) => {
                self.done = true;
                None
            }
            Ok(Some(r)) => {
                self.row_count += 1;
                Some(Ok(r))
            }
        }
    }
}
