use std::collections::HashMap;
use std::io;
use std::rc::Rc;

use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::lexer::Lexer;
use crate::quote_mode::QuoteMode;
use crate::record::CsvRecord;
use crate::token::{Token, TokenType};

// ── Builder ─────────────────────────────────────────────────────────────────

/// Builder for [`CsvParser`].  Mirrors Java's `CSVParser.Builder`.
pub struct CsvParserBuilder<R: io::Read> {
    format: CsvFormat,
    reader: Option<R>,
    character_offset: i64,
    byte_offset: Option<i64>,
    record_number: u64,
    track_bytes: bool,
}

impl<R: io::Read> CsvParserBuilder<R> {
    /// Creates a new builder with a default format and no reader.
    pub fn new() -> Self {
        CsvParserBuilder {
            format: CsvFormat::default_format(),
            reader: None,
            character_offset: 0,
            byte_offset: None,
            record_number: 1,
            track_bytes: false,
        }
    }

    /// Sets the CSV format.
    pub fn set_format(mut self, format: CsvFormat) -> Self {
        self.format = format;
        self
    }

    /// Sets the reader.
    pub fn set_reader(mut self, reader: R) -> Self {
        self.reader = Some(reader);
        self
    }

    /// Sets the character offset (used when restarting mid-stream).
    pub fn set_character_offset(mut self, offset: i64) -> Self {
        self.character_offset = offset;
        self
    }

    /// Sets the byte offset.  By default (when `None`) the character offset is reused.
    pub fn set_byte_offset(mut self, offset: i64) -> Self {
        self.byte_offset = Some(offset);
        self
    }

    /// Sets the first record number to assign (default 1).
    pub fn set_record_number(mut self, record_number: u64) -> Self {
        self.record_number = record_number;
        self
    }

    /// Enables byte tracking.
    pub fn set_track_bytes(mut self, track_bytes: bool) -> Self {
        self.track_bytes = track_bytes;
        self
    }

    /// Builds the parser.
    pub fn build(self) -> Result<CsvParser<R>, CsvError> {
        let reader = self.reader.ok_or_else(|| CsvError::new("No reader set"))?;
        CsvParser::from_parts(
            reader,
            self.format,
            self.character_offset,
            self.byte_offset,
            self.record_number,
        )
    }
}

// ── Header helper ────────────────────────────────────────────────────────────

struct Headers {
    /// name → 0-based column index
    header_map: Option<Rc<HashMap<String, usize>>>,
    /// column names in declaration order (no nulls/blanks)
    header_names: Vec<String>,
}

// ── CsvParser ────────────────────────────────────────────────────────────────

/// CSV parser mirroring Java's `CSVParser`.
pub struct CsvParser<R: io::Read> {
    pub(crate) lexer: Lexer<R>,
    pub(crate) format: CsvFormat,
    pub(crate) record_number: u64,
    pub(crate) header_map: Option<Rc<HashMap<String, usize>>>,

    header_names: Vec<String>,
    header_comment: Option<String>,
    trailer_comment: Option<String>,
    character_offset: i64,
    byte_offset: i64,

    reusable_token: Token,
    /// Accumulates field values while building the current record.
    record_list: Vec<Option<String>>,
    /// Whether the parser has been logically closed.
    closed: bool,
}

impl<R: io::Read> CsvParser<R> {
    // ---- construction ----

    /// Convenience constructor: parse from a `reader` using the given `format`.
    pub fn new(reader: R, format: CsvFormat) -> Result<Self, CsvError> {
        Self::from_parts(reader, format, 0, None, 1)
    }

    /// Full constructor used by the builder and convenience methods.
    fn from_parts(
        reader: R,
        format: CsvFormat,
        character_offset: i64,
        byte_offset: Option<i64>,
        record_number: u64,
    ) -> Result<Self, CsvError> {
        let byte_offset_resolved = byte_offset.unwrap_or(character_offset);
        let lexer = Lexer::new(&format, reader);
        let reusable_token = Token::new();
        let mut parser = CsvParser {
            lexer,
            format,
            record_number: record_number.saturating_sub(1), // parser keeps next-to-assign - 1
            header_map: None,
            header_names: Vec::new(),
            header_comment: None,
            trailer_comment: None,
            character_offset,
            byte_offset: byte_offset_resolved,
            reusable_token,
            record_list: Vec::new(),
            closed: false,
        };
        // Eagerly read headers per Java constructor logic.
        let headers = parser.create_headers()?;
        parser.header_map = headers.header_map;
        parser.header_names = headers.header_names;
        Ok(parser)
    }

    // ---- builder factory ----

    /// Returns a builder for constructing a `CsvParser`.
    pub fn builder() -> CsvParserBuilder<R> {
        CsvParserBuilder::new()
    }

    // ---- header construction ----

    fn create_headers(&mut self) -> Result<Headers, CsvError> {
        let format_header: Option<Vec<String>> = self.format.get_header().map(|s| s.to_vec());
        if format_header.is_none() {
            return Ok(Headers {
                header_map: None,
                header_names: Vec::new(),
            });
        }
        let format_header = format_header.unwrap();
        let ignore_header_case = self.format.get_ignore_header_case();
        let mut hm: HashMap<String, usize> = if ignore_header_case {
            // use lowercase keys
            HashMap::new()
        } else {
            HashMap::new()
        };

        let header_record: Option<Vec<Option<String>>>;
        if format_header.is_empty() {
            // read first record as header
            let rec = self.next_record()?;
            if let Some(r) = rec {
                self.header_comment = r.comment.clone();
                header_record = Some(r.values.clone());
            } else {
                header_record = None;
            }
        } else {
            if self.format.get_skip_header_record() {
                let rec = self.next_record()?;
                if let Some(r) = rec {
                    self.header_comment = r.comment.clone();
                }
            }
            header_record = Some(format_header.into_iter().map(Some).collect());
        }

        let mut header_names: Vec<String> = Vec::new();
        if let Some(record) = header_record {
            let allow_missing = self.format.get_allow_missing_column_names();
            let dup_mode = self.format.get_duplicate_header_mode();
            let mut observed_missing = false;

            for (i, val) in record.iter().enumerate() {
                let header: &str = val.as_deref().unwrap_or("");
                let blank = header.trim().is_empty();
                let blank_allowed = allow_missing
                    || dup_mode == DuplicateHeaderMode::AllowEmpty
                    || dup_mode == DuplicateHeaderMode::AllowAll;
                if blank && !blank_allowed {
                    return Err(CsvError::Message(format!(
                        "A header name is missing in {:?}",
                        record
                    )));
                }
                let name = header.to_string();
                let key = if ignore_header_case {
                    name.to_lowercase()
                } else {
                    name.clone()
                };
                let contains_header = if blank {
                    observed_missing
                } else {
                    hm.contains_key(&key)
                };
                let duplicates_allowed = dup_mode == DuplicateHeaderMode::AllowAll;
                let empty_duplicates_allowed = dup_mode == DuplicateHeaderMode::AllowEmpty;
                if contains_header
                    && !duplicates_allowed
                    && !(blank && empty_duplicates_allowed)
                {
                    return Err(CsvError::DuplicateHeader(format!(
                        "The header contains a duplicate name: \"{}\" in {:?}. \
                         If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                        header, record
                    )));
                }
                observed_missing |= blank;
                // Java puts null headers into the map too; blank is not null, but we skip them
                // from header_names per Java (headerNames.add only when header != null).
                hm.insert(key, i);
                header_names.push(name);
            }
        }

        Ok(Headers {
            header_map: Some(Rc::new(hm)),
            header_names,
        })
    }

    // ---- null handling ----

    /// Mirrors Java's `handleNull`.
    fn handle_null(&self, input: &str) -> Option<String> {
        let is_quoted = self.reusable_token.is_quoted;
        let null_string: Option<&str> = self.format.get_null_string();
        let strict_quote_mode = self.is_strict_quote_mode();

        if let Some(ns) = null_string {
            if input == ns {
                // "NULL" vs NULL – in strict mode keep it if quoted
                return if strict_quote_mode && is_quoted {
                    Some(input.to_string())
                } else {
                    None
                };
            }
        }
        // No null-string: in strict mode an unquoted empty field is null
        if strict_quote_mode && null_string.is_none() && input.is_empty() && !is_quoted {
            return None;
        }
        Some(input.to_string())
    }

    fn is_strict_quote_mode(&self) -> bool {
        matches!(
            self.format.get_quote_mode(),
            Some(QuoteMode::AllNonNull) | Some(QuoteMode::NonNumeric)
        )
    }

    // ---- record accumulation helpers ----

    /// Adds the current token content to `record_list`.
    fn add_record_value(&mut self, last_record: bool) {
        let raw = self.reusable_token.content.clone();
        let input = if self.format.get_trim() {
            raw.trim().to_string()
        } else {
            raw
        };
        // Drop trailing empty field produced by an actual trailing delimiter,
        // but only when the field was NOT quoted.
        if last_record
            && input.is_empty()
            && self.format.get_trailing_delimiter()
            && !self.reusable_token.is_quoted
        {
            return;
        }
        let value = self.handle_null(&input);
        self.record_list.push(value);
    }

    // ---- core parsing ----

    /// Returns the next record, or `None` at end of input.
    ///
    /// Mirrors Java's `nextRecord()`.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        self.record_list.clear();
        let mut comment_sb: Option<String> = None;

        let start_char_pos = self.lexer.get_character_position() + self.character_offset;
        let start_byte_pos = self.lexer.get_bytes_read() + self.byte_offset;

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;

            match self.reusable_token.type_ {
                TokenType::Token => {
                    self.add_record_value(false);
                }
                TokenType::EoRecord => {
                    self.add_record_value(true);
                }
                TokenType::Eof => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    } else if let Some(ref sb) = comment_sb {
                        self.trailer_comment = Some(sb.clone());
                    }
                }
                TokenType::Invalid => {
                    return Err(CsvError::InvalidParseSequence(format!(
                        "(line {}) invalid parse sequence",
                        self.lexer.get_current_line_number()
                    )));
                }
                TokenType::Comment => {
                    let content = self.reusable_token.content.clone();
                    match comment_sb.as_mut() {
                        None => comment_sb = Some(content),
                        Some(sb) => {
                            sb.push('\n');
                            sb.push_str(&content);
                        }
                    }
                    // Treat comment as TOKEN so the loop continues.
                    self.reusable_token.type_ = TokenType::Token;
                }
            }

            if self.reusable_token.type_ != TokenType::Token {
                break;
            }
        }

        if self.record_list.is_empty() {
            return Ok(None);
        }

        self.record_number += 1;
        let comment = comment_sb;
        let record = CsvRecord::new(
            self.record_list.clone(),
            self.header_map.clone(),
            comment,
            self.record_number,
            start_char_pos,
            start_byte_pos,
        );
        Ok(Some(record))
    }

    // ---- public API ----

    /// Returns a copy of the header map (case-insensitive if the format requests it).
    pub fn get_header_map(&self) -> Option<HashMap<String, usize>> {
        self.header_map.as_ref().map(|hm| hm.as_ref().clone())
    }

    /// Returns the raw (shared) header map.
    pub fn get_header_map_raw(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_ref().map(|hm| hm.as_ref())
    }

    /// Returns an ordered list of header names.
    pub fn get_header_names(&self) -> &[String] {
        &self.header_names
    }

    /// Returns the header comment, if any.
    pub fn get_header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Returns `true` if there is a header comment.
    pub fn has_header_comment(&self) -> bool {
        self.header_comment.is_some()
    }

    /// Returns the trailer comment, if any.
    pub fn get_trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Returns `true` if there is a trailer comment.
    pub fn has_trailer_comment(&self) -> bool {
        self.trailer_comment.is_some()
    }

    /// Returns the current line number in the input stream.
    pub fn get_current_line_number(&self) -> i64 {
        self.lexer.get_current_line_number()
    }

    /// Returns the first end-of-line string encountered.
    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.lexer.get_first_eol()
    }

    /// Returns the current record number (1-based, last record returned).
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns `true` if the parser has been closed.
    pub fn is_closed(&self) -> bool {
        self.lexer.is_closed()
    }

    /// Closes the underlying lexer/reader.
    pub fn close(&mut self) {
        self.lexer.close();
        self.closed = true;
    }

    /// Reads all remaining records into a `Vec`.
    pub fn get_records(&mut self) -> Result<Vec<CsvRecord>, CsvError> {
        let mut records = Vec::new();
        let mut row: i64 = 0;
        loop {
            row += 1;
            if !self.format.use_row(row) {
                break;
            }
            match self.next_record()? {
                None => break,
                Some(rec) => records.push(rec),
            }
        }
        Ok(records)
    }

    /// Returns an iterator over records, respecting `maxRows`.
    pub fn records(self) -> Records<R> {
        Records {
            parser: self,
            row_count: 0,
        }
    }
}

// ── Records iterator ─────────────────────────────────────────────────────────

/// Iterator over `CsvRecord`s produced by a `CsvParser`.
pub struct Records<R: io::Read> {
    parser: CsvParser<R>,
    row_count: i64,
}

impl<R: io::Read> Iterator for Records<R> {
    type Item = Result<CsvRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.parser.is_closed() {
            return None;
        }
        self.row_count += 1;
        if !self.parser.format.use_row(self.row_count) {
            return None;
        }
        match self.parser.next_record() {
            Ok(Some(rec)) => Some(Ok(rec)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}
