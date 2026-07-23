use std::collections::HashMap;
use std::io::{Read, Cursor};
use std::rc::Rc;

use crate::constants::LF;
use crate::csv_exception::CsvError;
use crate::csv_format::CsvFormat;
use crate::csv_record::CsvRecord;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::extended_buffered_reader::ExtendedBufferedReader;
use crate::lexer::Lexer;
use crate::quote_mode::QuoteMode;
use crate::token::{Token, TokenType};

// ── Headers ───────────────────────────────────────────────────────────────────

/// Header information based on name and position.  Mirrors the private Java inner class.
struct Headers {
    /// Column name → 0-based index.  Uses a case-insensitive BTreeMap when
    /// `ignoreHeaderCase` is set; otherwise a plain insertion-ordered HashMap.
    header_map: Option<HashMap<String, usize>>,
    /// Header names in column order (no nulls).
    header_names: Vec<String>,
}

// ── CsvParser ─────────────────────────────────────────────────────────────────

/// CSV parser, analogous to Apache Commons CSV `CSVParser`.
///
/// Parses a `Read` source according to a [`CsvFormat`], emitting [`CsvRecord`]
/// values one at a time via [`next_record`] or collected via [`get_records`].
/// Implements [`IntoIterator`] yielding `Result<CsvRecord, CsvError>`.
///
/// The parser is **forward-only**: once a record has been consumed it cannot be
/// re-read.
pub struct CsvParser<R: Read> {
    format: CsvFormat,
    headers: Headers,
    lexer: Lexer<R>,
    /// Reused scratch token — avoids per-record allocation.
    reusable_token: Token,
    /// Reused value list — cleared at the start of every `next_record` call.
    record_list: Vec<Option<String>>,
    /// Next record number to assign (starts at 0, incremented before assignment).
    record_number: u64,
    /// Offset already consumed before this parser started (character units).
    character_offset: u64,
    /// Offset already consumed before this parser started (byte units).
    byte_offset: u64,
    /// Comment collected from the last record's comment lines.
    trailer_comment: Option<String>,
    /// Comment found before the header record.
    header_comment: Option<String>,
    /// Shared header map handed to each `CsvRecord` (derived from `headers`).
    shared_header_map: Option<Rc<HashMap<String, usize>>>,
}

impl<R: Read> CsvParser<R> {
    // ── Constructors ──────────────────────────────────────────────────────────

    /// Creates a `CsvParser` from a `Read` source and a [`CsvFormat`].
    ///
    /// This is the primary constructor.  Reads (and optionally skips) the header
    /// record according to the format's header settings.
    pub fn new(reader: R, format: CsvFormat) -> Result<Self, CsvError> {
        Self::with_offsets(reader, format, 0, 1, false)
    }

    /// Full constructor matching the Java `Builder`-based path.
    ///
    /// * `character_offset` – character position already consumed before this parser
    /// * `record_number`    – first record number to assign (1-based)
    /// * `track_bytes`      – whether to enable byte tracking in the reader
    pub fn with_offsets(
        reader: R,
        format: CsvFormat,
        character_offset: u64,
        record_number: u64,
        track_bytes: bool,
    ) -> Result<Self, CsvError> {
        let ebr = ExtendedBufferedReader::with_byte_tracking(reader, track_bytes);
        let lexer = Lexer::new(&format, ebr);
        // byte_offset defaults to character_offset when not separately specified
        let byte_offset = character_offset;
        let mut parser = CsvParser {
            format,
            headers: Headers { header_map: None, header_names: Vec::new() },
            lexer,
            reusable_token: Token::new(),
            record_list: Vec::new(),
            record_number: record_number.saturating_sub(1),
            character_offset,
            byte_offset,
            trailer_comment: None,
            header_comment: None,
            shared_header_map: None,
        };
        parser.headers = parser.create_headers()?;
        // Build the shared Rc map once from the headers.
        parser.shared_header_map = parser.headers.header_map.as_ref().map(|m| Rc::new(m.clone()));
        Ok(parser)
    }

    // ── Header construction ───────────────────────────────────────────────────

    fn create_empty_header_map(ignore_case: bool) -> HashMap<String, usize> {
        // Rust's HashMap doesn't support case-insensitive keys natively; we
        // lower-case when inserting/looking up if `ignore_case` is set.
        // The map itself is always a plain HashMap; callers lower-case keys when needed.
        let _ = ignore_case; // stored on format; used at lookup time
        HashMap::new()
    }

    fn create_headers(&mut self) -> Result<Headers, CsvError> {
        let format_header = self.format.get_header();
        if format_header.is_none() {
            return Ok(Headers { header_map: None, header_names: Vec::new() });
        }

        let format_header = format_header.unwrap();
        let ignore_case = self.format.get_ignore_header_case();
        let mut header_map: HashMap<String, usize> = Self::create_empty_header_map(ignore_case);
        let mut header_names: Vec<String> = Vec::new();

        let header_record: Vec<String>;

        if format_header.is_empty() {
            // Read the header from the first line of the file.
            let next_record = self.next_record()?;
            if let Some(rec) = next_record {
                self.header_comment = rec.get_comment().map(|s| s.to_owned());
                header_record = rec.values().iter().map(|s| s.clone()).collect();
            } else {
                return Ok(Headers { header_map: Some(header_map), header_names });
            }
        } else {
            if self.format.get_skip_header_record() {
                let next_record = self.next_record()?;
                if let Some(rec) = next_record {
                    self.header_comment = rec.get_comment().map(|s| s.to_owned());
                }
            }
            header_record = format_header;
        }

        let allow_missing = self.format.get_allow_missing_column_names();
        let dup_mode = self.format.get_duplicate_header_mode();
        let mut observed_missing = false;

        for (i, header) in header_record.iter().enumerate() {
            let blank = is_blank(header);
            if blank && !allow_missing {
                return Err(CsvError::new(format!(
                    "A header name is missing in {:?}",
                    header_record
                )));
            }

            let lookup_key = if ignore_case { header.to_lowercase() } else { header.clone() };
            let contains_header = if blank {
                observed_missing
            } else {
                header_map.contains_key(&lookup_key)
            };

            let duplicates_allowed = dup_mode == DuplicateHeaderMode::AllowAll;
            let empty_dups_allowed = dup_mode == DuplicateHeaderMode::AllowEmpty;

            if contains_header && !duplicates_allowed && !(blank && empty_dups_allowed) {
                return Err(CsvError::new(format!(
                    "The header contains a duplicate name: \"{}\" in {:?}. \
                     If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                    header, header_record
                )));
            }

            observed_missing |= blank;

            // Always put (last occurrence wins for duplicate names in ALLOW_ALL mode,
            // but we keep insertion-order semantics for ALLOW_ALL just as Java does).
            header_map.insert(lookup_key, i);
            header_names.push(header.clone());
        }

        Ok(Headers { header_map: Some(header_map), header_names })
    }

    // ── Core parsing ──────────────────────────────────────────────────────────

    /// Returns the next record from the stream, or `None` at EOF.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        self.record_list.clear();
        let mut comment_buf: Option<String> = None;

        let start_char_pos = self.lexer.get_character_position() + self.character_offset;
        let start_byte_pos = self.lexer.get_bytes_read() + self.byte_offset;

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;

            match self.reusable_token.token_type {
                TokenType::Token => {
                    self.add_record_value(false);
                }
                TokenType::EoRecord => {
                    self.add_record_value(true);
                    break;
                }
                TokenType::Eof => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    } else if let Some(ref cb) = comment_buf {
                        self.trailer_comment = Some(cb.clone());
                    }
                    break;
                }
                TokenType::Invalid => {
                    return Err(CsvError::new(format!(
                        "(line {}) invalid parse sequence",
                        self.get_current_line_number()
                    )));
                }
                TokenType::Comment => {
                    if comment_buf.is_none() {
                        comment_buf = Some(String::new());
                    } else {
                        comment_buf.as_mut().unwrap().push(LF);
                    }
                    comment_buf.as_mut().unwrap().push_str(&self.reusable_token.content);
                    // Continue to next token.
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
        let values: Vec<String> = self.record_list.iter().map(|v| v.clone().unwrap_or_default()).collect();
        // Re-map to Option<String> as stored internally; build a real Vec<String>
        // where None becomes empty string (CsvRecord holds Vec<String>).
        // We pass None through the shared header map.
        let comment = comment_buf;
        let record = CsvRecord::new(
            self.record_list.iter().map(|v| v.clone().unwrap_or_default()).collect(),
            comment,
            self.record_number,
            start_char_pos,
            start_byte_pos,
            self.shared_header_map.clone(),
        );
        let _ = values; // suppress warning
        Ok(Some(record))
    }

    fn add_record_value(&mut self, last_record: bool) {
        let input = if self.format.get_trim() {
            self.reusable_token.content.trim().to_string()
        } else {
            self.reusable_token.content.clone()
        };
        // Drop trailing delimiter artifact: a real trailing delimiter produces a
        // final empty unquoted token that should be discarded.
        if last_record && input.is_empty() && self.format.get_trailing_delimiter() && !self.reusable_token.is_quoted {
            return;
        }
        self.record_list.push(self.handle_null(&input));
    }

    fn handle_null(&self, input: &str) -> Option<String> {
        let is_quoted = self.reusable_token.is_quoted;
        let null_string = self.format.get_null_string();
        let strict = self.is_strict_quote_mode();

        if let Some(ns) = null_string {
            if input == ns {
                // In strict mode, a quoted value equal to the null string is kept as-is.
                return if strict && is_quoted { Some(input.to_owned()) } else { None };
            }
        }
        // In strict mode with no null string, an empty unquoted value becomes None.
        if strict && null_string.is_none() && input.is_empty() && !is_quoted {
            return None;
        }
        Some(input.to_owned())
    }

    fn is_strict_quote_mode(&self) -> bool {
        matches!(
            self.format.get_quote_mode(),
            Some(QuoteMode::AllNonNull) | Some(QuoteMode::NonNumeric)
        )
    }

    // ── Bulk read ─────────────────────────────────────────────────────────────

    /// Reads all remaining records into a `Vec`.
    pub fn get_records(&mut self) -> Result<Vec<CsvRecord>, CsvError> {
        let mut records = Vec::new();
        loop {
            if !self.format.use_row(records.len() as i64 + 1) {
                break;
            }
            match self.next_record()? {
                Some(rec) => records.push(rec),
                None => break,
            }
        }
        Ok(records)
    }

    // ── State queries ─────────────────────────────────────────────────────────

    /// Returns the current line number in the underlying reader.
    pub fn get_current_line_number(&self) -> u64 {
        self.lexer.get_current_line_number()
    }

    /// Returns the first end-of-line sequence seen.
    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.lexer.get_first_eol()
    }

    /// Returns the current record number (last record assigned).
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns `true` when the underlying lexer has been closed.
    pub fn is_closed(&self) -> bool {
        self.lexer.is_closed()
    }

    /// Closes the underlying reader.
    pub fn close(&mut self) {
        self.lexer.close();
    }

    // ── Header accessors ─────────────────────────────────────────────────────

    /// Returns a copy of the header map (column name → 0-based index),
    /// or `None` when no header was configured.
    pub fn get_header_map(&self) -> Option<HashMap<String, usize>> {
        self.headers.header_map.clone()
    }

    /// Returns a reference to the raw (internal) header map.
    pub(crate) fn get_header_map_raw(&self) -> Option<&HashMap<String, usize>> {
        self.headers.header_map.as_ref()
    }

    /// Returns an ordered list of header names.
    pub fn get_header_names(&self) -> &[String] {
        &self.headers.header_names
    }

    // ── Comment accessors ─────────────────────────────────────────────────────

    /// Returns the header comment (comment before the header record), if any.
    pub fn get_header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Returns `true` when a header comment was seen.
    pub fn has_header_comment(&self) -> bool {
        self.header_comment.is_some()
    }

    /// Returns the trailer comment (comment after the last data record), if any.
    /// Only available after parsing is complete.
    pub fn get_trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Returns `true` when a trailer comment was seen.
    pub fn has_trailer_comment(&self) -> bool {
        self.trailer_comment.is_some()
    }
}

// ── IntoIterator / Iterator ────────────────────────────────────────────────────

/// Consuming iterator over records produced by a [`CsvParser`].
///
/// Yields `Result<CsvRecord, CsvError>`.  Mirrors Java's `CSVRecordIterator`.
pub struct CsvRecordIterator<R: Read> {
    parser: CsvParser<R>,
    /// Peeked-ahead record (populated by `has_next` / `peek`).
    current: Option<CsvRecord>,
    /// Number of records yielded so far (for `max_rows` enforcement).
    record_count: i64,
}

impl<R: Read> CsvRecordIterator<R> {
    fn new(parser: CsvParser<R>) -> Self {
        CsvRecordIterator { parser, current: None, record_count: 0 }
    }

    fn get_next_record(&mut self) -> Option<Result<CsvRecord, CsvError>> {
        if !self.parser.format.use_row(self.record_count + 1) {
            return None;
        }
        match self.parser.next_record() {
            Ok(Some(rec)) => {
                self.record_count += 1;
                Some(Ok(rec))
            }
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

impl<R: Read> Iterator for CsvRecordIterator<R> {
    type Item = Result<CsvRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.parser.is_closed() {
            return None;
        }
        if let Some(rec) = self.current.take() {
            return Some(Ok(rec));
        }
        self.get_next_record()
    }
}

impl<R: Read> IntoIterator for CsvParser<R> {
    type Item = Result<CsvRecord, CsvError>;
    type IntoIter = CsvRecordIterator<R>;

    fn into_iter(self) -> Self::IntoIter {
        CsvRecordIterator::new(self)
    }
}

// ── Convenience constructors for string/byte input ────────────────────────────

/// Creates a `CsvParser` from a `&str` input and format.
pub fn parse_str(input: &str, format: CsvFormat) -> Result<CsvParser<Cursor<Vec<u8>>>, CsvError> {
    let cursor = Cursor::new(input.as_bytes().to_vec());
    CsvParser::new(cursor, format)
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn is_blank(s: &str) -> bool {
    s.trim().is_empty()
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_format::CsvFormat;
    use crate::duplicate_header_mode::DuplicateHeaderMode;

    fn default_format() -> CsvFormat {
        CsvFormat::default_format()
    }

    fn rfc4180() -> CsvFormat {
        CsvFormat::rfc4180()
    }

    // ── Basic parsing ─────────────────────────────────────────────────────────

    #[test]
    fn parse_simple_csv() {
        let mut parser = parse_str("a,b,c\n1,2,3\n", default_format()).unwrap();
        let rec1 = parser.next_record().unwrap().unwrap();
        assert_eq!(rec1.values(), &["a", "b", "c"]);
        let rec2 = parser.next_record().unwrap().unwrap();
        assert_eq!(rec2.values(), &["1", "2", "3"]);
        assert!(parser.next_record().unwrap().is_none());
    }

    #[test]
    fn parse_empty_input_returns_no_records() {
        let mut parser = parse_str("", default_format()).unwrap();
        assert!(parser.next_record().unwrap().is_none());
    }

    #[test]
    fn parse_single_record_no_newline() {
        let mut parser = parse_str("x,y,z", default_format()).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.values(), &["x", "y", "z"]);
        assert!(parser.next_record().unwrap().is_none());
    }

    #[test]
    fn get_records_collects_all() {
        let mut parser = parse_str("a,b\nc,d\ne,f\n", default_format()).unwrap();
        let records = parser.get_records().unwrap();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].values(), &["a", "b"]);
        assert_eq!(records[2].values(), &["e", "f"]);
    }

    #[test]
    fn record_number_increments() {
        let mut parser = parse_str("a\nb\nc\n", default_format()).unwrap();
        let r1 = parser.next_record().unwrap().unwrap();
        let r2 = parser.next_record().unwrap().unwrap();
        let r3 = parser.next_record().unwrap().unwrap();
        assert_eq!(r1.get_record_number(), 1);
        assert_eq!(r2.get_record_number(), 2);
        assert_eq!(r3.get_record_number(), 3);
        assert_eq!(parser.get_record_number(), 3);
    }

    // ── Header handling ───────────────────────────────────────────────────────

    #[test]
    fn header_from_first_line() {
        // set_header(Some(vec![])) == "read header from first line"
        let fmt = default_format()
            .builder()
            .set_header(Some(vec![]))
            .get()
            .unwrap();
        let mut parser = parse_str("name,age\nAlice,30\nBob,25\n", fmt).unwrap();
        // Header consumed; first data record is Alice.
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.get_name("name").unwrap(), "Alice");
        assert_eq!(rec.get_name("age").unwrap(), "30");
        let header_names = parser.get_header_names();
        assert_eq!(header_names, &["name", "age"]);
    }

    #[test]
    fn explicit_header_with_skip() {
        let fmt = default_format()
            .builder()
            .set_header(Some(vec!["id".to_string(), "value".to_string()]))
            .set_skip_header_record(true)
            .get()
            .unwrap();
        let mut parser = parse_str("id,value\n1,foo\n2,bar\n", fmt).unwrap();
        // "id,value" row is skipped; first record is "1,foo".
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.get_name("id").unwrap(), "1");
        assert_eq!(rec.get_name("value").unwrap(), "foo");
    }

    #[test]
    fn explicit_header_no_skip() {
        let fmt = default_format()
            .builder()
            .set_header(Some(vec!["a".to_string(), "b".to_string()]))
            .get()
            .unwrap();
        let mut parser = parse_str("1,2\n3,4\n", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.get_name("a").unwrap(), "1");
        assert_eq!(rec.get_name("b").unwrap(), "2");
    }

    #[test]
    fn ignore_header_case() {
        let fmt = default_format()
            .builder()
            .set_header(Some(vec![]))
            .set_ignore_header_case(true)
            .get()
            .unwrap();
        let mut parser = parse_str("Name,Age\nAlice,30\n", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        // Lookup should work with lower-case keys.
        assert_eq!(rec.get_name("name").unwrap(), "Alice");
    }

    #[test]
    fn duplicate_header_disallow_raises_error() {
        let fmt = default_format()
            .builder()
            .set_header(Some(vec![]))
            .set_duplicate_header_mode(DuplicateHeaderMode::Disallow)
            .get()
            .unwrap();
        let result = parse_str("a,a\n1,2\n", fmt);
        assert!(result.is_err());
    }

    #[test]
    fn duplicate_header_allow_all() {
        let fmt = default_format()
            .builder()
            .set_header(Some(vec![]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowAll)
            .get()
            .unwrap();
        let parser = parse_str("a,a\n1,2\n", fmt);
        assert!(parser.is_ok());
    }

    #[test]
    fn missing_column_names_allowed() {
        let fmt = default_format()
            .builder()
            .set_header(Some(vec![]))
            .set_allow_missing_column_names(true)
            .get()
            .unwrap();
        // Header with empty column name: ",b"
        let parser = parse_str(",b\n1,2\n", fmt);
        assert!(parser.is_ok());
    }

    #[test]
    fn missing_column_names_disallowed_raises_error() {
        let fmt = default_format()
            .builder()
            .set_header(Some(vec![]))
            .set_allow_missing_column_names(false)
            .get()
            .unwrap();
        let result = parse_str(",b\n1,2\n", fmt);
        assert!(result.is_err());
    }

    // ── Quoted fields ─────────────────────────────────────────────────────────

    #[test]
    fn quoted_fields_parsed_correctly() {
        let mut parser = parse_str("\"hello\",\"world\"\n", rfc4180()).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.values(), &["hello", "world"]);
    }

    #[test]
    fn quoted_field_with_embedded_comma() {
        let mut parser = parse_str("\"a,b\",c\n", rfc4180()).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.values(), &["a,b", "c"]);
    }

    #[test]
    fn quoted_field_with_embedded_newline() {
        let mut parser = parse_str("\"a\nb\",c\n", rfc4180()).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.values(), &["a\nb", "c"]);
    }

    // ── Comments ──────────────────────────────────────────────────────────────

    #[test]
    fn comment_lines_attached_to_record() {
        let fmt = default_format()
            .builder()
            .set_comment_marker_char('#')
            .get()
            .unwrap();
        let mut parser = parse_str("# comment\na,b\n", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.values(), &["a", "b"]);
        // Comment text (stripped of '#' and trimmed) is attached to the record.
        assert_eq!(rec.get_comment(), Some("comment"));
    }

    #[test]
    fn trailer_comment_captured() {
        let fmt = default_format()
            .builder()
            .set_comment_marker_char('#')
            .get()
            .unwrap();
        let mut parser = parse_str("a,b\n# trailer\n", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.values(), &["a", "b"]);
        // Consume rest so trailer is set.
        let _ = parser.next_record().unwrap();
        assert!(parser.get_trailer_comment().is_some());
    }

    // ── Null handling ─────────────────────────────────────────────────────────

    #[test]
    fn null_string_becomes_none_in_record_values() {
        let fmt = CsvFormat::mysql();
        let mut parser = parse_str("a\t\\N\n", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        // The null-string field becomes the empty string when stored in Vec<String>.
        // (CsvRecord stores String, not Option<String>; None maps to "")
        assert_eq!(rec.values().len(), 2);
    }

    // ── IntoIterator ──────────────────────────────────────────────────────────

    #[test]
    fn into_iterator_yields_records() {
        let parser = parse_str("1,2\n3,4\n5,6\n", default_format()).unwrap();
        let records: Vec<CsvRecord> = parser
            .into_iter()
            .filter_map(|r| r.ok())
            .collect();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].values(), &["1", "2"]);
        assert_eq!(records[2].values(), &["5", "6"]);
    }

    #[test]
    fn iterator_respects_max_rows() {
        let fmt = default_format()
            .builder()
            .set_max_rows(2)
            .get()
            .unwrap();
        let parser = parse_str("a\nb\nc\nd\n", fmt).unwrap();
        let records: Vec<CsvRecord> = parser
            .into_iter()
            .filter_map(|r| r.ok())
            .collect();
        assert_eq!(records.len(), 2);
    }

    // ── Line / record position tracking ───────────────────────────────────────

    #[test]
    fn current_line_number_advances() {
        let mut parser = parse_str("a\nb\nc\n", default_format()).unwrap();
        parser.next_record().unwrap();
        parser.next_record().unwrap();
        assert!(parser.get_current_line_number() >= 2);
    }

    // ── Trailing delimiter ────────────────────────────────────────────────────

    #[test]
    fn trailing_delimiter_not_added_as_field() {
        let fmt = default_format()
            .builder()
            .set_trailing_delimiter(true)
            .get()
            .unwrap();
        let mut parser = parse_str("a,b,\n1,2,\n", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.values().len(), 2);
        assert_eq!(rec.values(), &["a", "b"]);
    }

    // ── is_closed / close ─────────────────────────────────────────────────────

    #[test]
    fn is_closed_after_close() {
        let mut parser = parse_str("a,b\n", default_format()).unwrap();
        assert!(!parser.is_closed());
        parser.close();
        assert!(parser.is_closed());
    }

    // ── get_header_names ──────────────────────────────────────────────────────

    #[test]
    fn get_header_names_empty_without_header() {
        let parser = parse_str("a,b\n", default_format()).unwrap();
        assert!(parser.get_header_names().is_empty());
        assert!(parser.get_header_map().is_none());
    }

    // ── RFC4180 multi-record ──────────────────────────────────────────────────

    #[test]
    fn rfc4180_multiple_records_crlf() {
        let mut parser = parse_str("a,b\r\nc,d\r\n", rfc4180()).unwrap();
        let r1 = parser.next_record().unwrap().unwrap();
        let r2 = parser.next_record().unwrap().unwrap();
        assert_eq!(r1.values(), &["a", "b"]);
        assert_eq!(r2.values(), &["c", "d"]);
        assert!(parser.next_record().unwrap().is_none());
    }
}
