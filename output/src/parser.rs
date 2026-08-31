use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;

use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::lexer::Lexer;
use crate::quote_mode::QuoteMode;
use crate::reader::ExtendedBufferedReader;
use crate::record::CsvRecord;
use crate::token::{Token, TokenType};

/// Shared header map: name -> column index and ordered list of names.
/// Wrapped in `Arc` so each `CsvRecord` can hold a reference without
/// keeping the parser alive.
#[derive(Debug, Clone)]
pub struct Headers {
    /// Column name -> 0-based column index.
    /// When `ignore_case` was set during construction, keys are lowercased.
    pub name_to_index: HashMap<String, usize>,
    /// Ordered list of header names (preserves CSV column order, original case).
    pub names: Vec<String>,
}

impl Headers {
    /// Build a `Headers` from an ordered name list.
    /// When `ignore_case` is true the map keys are stored lowercased so that
    /// `get_index` can do case-insensitive lookups.
    pub fn new(names: Vec<String>, ignore_case: bool) -> Self {
        let mut name_to_index: HashMap<String, usize> = HashMap::new();
        for (i, name) in names.iter().enumerate() {
            let key = if ignore_case {
                name.to_lowercase()
            } else {
                name.clone()
            };
            // Last occurrence wins (matches Java LinkedHashMap.put semantics)
            name_to_index.insert(key, i);
        }
        Headers { name_to_index, names }
    }

    /// Look up a column index by name. When the map was built with
    /// `ignore_case = true` the lookup is also performed with a lowercased key.
    pub fn get_index(&self, name: &str) -> Option<usize> {
        // Try exact first; if missing try lowercase (case-insensitive was set)
        if let Some(&i) = self.name_to_index.get(name) {
            return Some(i);
        }
        self.name_to_index.get(&name.to_lowercase()).copied()
    }
}

// ---------------------------------------------------------------------------
// CsvParser
// ---------------------------------------------------------------------------

/// Ports Java `CSVParser` — parses a CSV input into `CsvRecord`s.
pub struct CsvParser {
    /// The underlying lexer; `None` after `close()`.
    lexer: Option<Lexer>,
    format: CsvFormat,
    headers: Option<Arc<Headers>>,
    /// Next record number to assign (starts at 0 before first record; incremented
    /// just before a record is returned so it is 1-based when read).
    record_number: u64,
    /// Character offset added to lexer positions (for partial-stream parsing).
    character_offset: u64,
    /// Byte offset added to lexer byte positions.
    byte_offset: u64,
    /// Reusable token buffer — cleared between calls to `next_record`.
    reusable_token: Token,
    /// Accumulator for the current record's field values (reused across records).
    record_list: Vec<Option<String>>,
    /// Comment attached to the header record (text of leading comment lines).
    header_comment: Option<String>,
    /// Comment appearing after the last data record and before EOF.
    trailer_comment: Option<String>,
    /// Lookahead record used by the `Iterator` implementation.
    #[allow(dead_code)]
    peeked: Option<CsvRecord>,
    /// How many records the iterator has yielded (for maxRows enforcement).
    iter_count: u64,
}

impl CsvParser {
    // -----------------------------------------------------------------------
    // Constructors / factory
    // -----------------------------------------------------------------------

    /// Create a parser from any `Read` source and a format.
    pub fn new(reader: Box<dyn Read>, format: CsvFormat) -> Result<Self, CsvError> {
        ParserBuilder::new(format).build(reader)
    }

    /// Create a parser from a string input.
    pub fn from_str(input: &str, format: CsvFormat) -> Result<Self, CsvError> {
        let reader: Box<dyn Read> = Box::new(std::io::Cursor::new(input.to_owned().into_bytes()));
        Self::new(reader, format)
    }

    // -----------------------------------------------------------------------
    // Internal construction helper (called from ParserBuilder)
    // -----------------------------------------------------------------------

    fn build_from(reader: Box<dyn Read>, format: CsvFormat, character_offset: u64, byte_offset: u64, record_number: u64) -> Result<Self, CsvError> {
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(format.clone(), ebr);
        let mut parser = CsvParser {
            lexer: Some(lexer),
            format,
            headers: None,
            record_number: record_number.saturating_sub(1),
            character_offset,
            byte_offset,
            reusable_token: Token::new(),
            record_list: Vec::new(),
            header_comment: None,
            trailer_comment: None,
            peeked: None,
            iter_count: 0,
        };
        parser.headers = parser.create_headers()?;
        Ok(parser)
    }

    // -----------------------------------------------------------------------
    // Header creation — ports CSVParser.createHeaders()
    // -----------------------------------------------------------------------

    fn create_headers(&mut self) -> Result<Option<Arc<Headers>>, CsvError> {
        let format_header = match self.format.header() {
            None => return Ok(None),
            Some(h) => h.to_vec(), // clone to avoid borrow conflict
        };

        let ignore_case = self.format.ignore_header_case();

        let mut header_names: Vec<String> = Vec::new();

        let header_record: Vec<String>;
        if format_header.is_empty() {
            // Read the first record from the file and use its values as headers
            match self.next_record()? {
                None => {
                    // Empty input – no headers
                    return Ok(Some(Arc::new(Headers { name_to_index: HashMap::new(), names: Vec::new() })));
                }
                Some(rec) => {
                    self.header_comment = rec.get_comment().map(|s| s.to_owned());
                    header_record = rec.values().iter().map(|v| {
                        v.as_deref().unwrap_or("").to_owned()
                    }).collect();
                }
            }
            // Reset record_number: the header row is not a data record
            self.record_number = 0;
        } else {
            // User-supplied header names; optionally skip the first row
            if self.format.skip_header_record() {
                if let Some(rec) = self.next_record()? {
                    self.header_comment = rec.get_comment().map(|s| s.to_owned());
                }
                // Reset record_number: the skipped header row is not a data record
                self.record_number = 0;
            }
            header_record = format_header;
        }

        // Build name → index map, enforcing duplicate-header-mode rules
        let mut name_to_index: HashMap<String, usize> = HashMap::new();
        let mut observed_missing = false;

        for (i, header) in header_record.iter().enumerate() {
            let blank = is_blank(header);
            if blank && !self.format.allow_missing_column_names() {
                return Err(CsvError::FormatConfig(format!(
                    "A header name is missing in {}",
                    java_array_str(&header_record)
                )));
            }

            let map_key = if ignore_case {
                header.to_lowercase()
            } else {
                header.clone()
            };

            let contains_header = if blank {
                observed_missing
            } else {
                name_to_index.contains_key(&map_key)
            };

            let header_mode = self.format.duplicate_header_mode();
            let duplicates_allowed = header_mode == DuplicateHeaderMode::AllowAll;
            let empty_duplicates_allowed = header_mode == DuplicateHeaderMode::AllowEmpty;

            if contains_header && !duplicates_allowed && !(blank && empty_duplicates_allowed) {
                return Err(CsvError::FormatConfig(format!(
                    "The header contains a duplicate name: \"{}\" in {}. \
                     If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                    header, java_array_str(&header_record)
                )));
            }

            observed_missing |= blank;

            // Java only adds non-null headers; since Rust has no null, skip if
            // the raw string is empty AND blank (matches the null-check in Java).
            // Actually Java: `if (header != null)` — in our port null headers
            // simply don't exist, so we always add.
            name_to_index.insert(map_key, i);
            header_names.push(header.clone());
        }

        Ok(Some(Arc::new(Headers { name_to_index, names: header_names })))
    }

    // -----------------------------------------------------------------------
    // nextRecord — ports CSVParser.nextRecord()
    // -----------------------------------------------------------------------

    /// Parse and return the next record, or `None` at EOF.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        self.record_list.clear();
        let mut comment_sb: Option<String> = None;

        let start_char_position = match &self.lexer {
            Some(lx) => lx.character_position() + self.character_offset,
            None => return Ok(None),
        };
        let _start_byte_position = match &self.lexer {
            Some(lx) => lx.byte_position() + self.byte_offset,
            None => return Ok(None),
        };

        loop {
            self.reusable_token.reset();

            {
                let lx = match self.lexer.as_mut() {
                    Some(l) => l,
                    None => return Ok(None),
                };
                lx.next_token(&mut self.reusable_token)?;
            }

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
                    } else if let Some(ref sb) = comment_sb {
                        self.trailer_comment = Some(sb.clone());
                    }
                }
                TokenType::Invalid => {
                    let line = match &self.lexer {
                        Some(lx) => lx.current_line_number(),
                        None => 0,
                    };
                    return Err(CsvError::InvalidInput(format!(
                        "(line {}) invalid parse sequence", line
                    )));
                }
                TokenType::Comment => {
                    if let Some(ref mut sb) = comment_sb {
                        sb.push('\n');
                        sb.push_str(&self.reusable_token.content);
                    } else {
                        comment_sb = Some(self.reusable_token.content.clone());
                    }
                    // Treat as TOKEN to continue reading the record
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
        let values = std::mem::take(&mut self.record_list);
        let comment = comment_sb;
        let headers = self.headers.clone();

        Ok(Some(CsvRecord::new(
            values,
            headers,
            comment,
            self.record_number,
            start_char_position,
        )))
    }

    // -----------------------------------------------------------------------
    // addRecordValue helper
    // -----------------------------------------------------------------------

    fn add_record_value(&mut self, last_record: bool) {
        // Trim if the format requests it (Java: format.trim(content))
        // Take the content string out of the token to avoid cloning; token.reset()
        // will clear it at the start of the next iteration anyway.
        let raw: String = if self.format.trim() {
            let trimmed = trim_control(self.reusable_token.content.as_str());
            // Clear the content so the capacity is preserved for next token.
            self.reusable_token.content.clear();
            trimmed
        } else {
            // Move the content out (zero-cost) rather than cloning it.
            std::mem::take(&mut self.reusable_token.content)
        };

        // Drop a trailing unquoted empty field produced by a trailing delimiter
        if last_record && raw.is_empty() && self.format.trailing_delimiter() && !self.reusable_token.is_quoted {
            return;
        }

        let is_quoted = self.reusable_token.is_quoted;
        self.record_list.push(self.handle_null(raw, is_quoted));
    }

    // -----------------------------------------------------------------------
    // handleNull — ports CSVParser.handleNull()
    // -----------------------------------------------------------------------

    fn handle_null(&self, input: String, is_quoted: bool) -> Option<String> {
        let null_string = self.format.null_string();
        let strict_quote_mode = self.is_strict_quote_mode();

        if let Some(ns) = null_string {
            if input == ns {
                // If strict quote mode AND the field was quoted → keep the literal value
                if strict_quote_mode && is_quoted {
                    return Some(input);
                }
                return None;
            }
        }

        // No nullString set: in strict quote mode an unquoted empty field becomes null
        if strict_quote_mode && null_string.is_none() && input.is_empty() && !is_quoted {
            return None;
        }

        Some(input)
    }

    // -----------------------------------------------------------------------
    // isStrictQuoteMode helper
    // -----------------------------------------------------------------------

    fn is_strict_quote_mode(&self) -> bool {
        matches!(
            self.format.quote_mode(),
            Some(QuoteMode::AllNonNull) | Some(QuoteMode::NonNumeric)
        )
    }

    // -----------------------------------------------------------------------
    // use_row — mirrors Java CSVFormat.useRow(long)
    // maxRows == 0 means unlimited; > 0 means stop after that many rows.
    // -----------------------------------------------------------------------

    fn use_row(&self, row: u64) -> bool {
        let max = self.format.max_rows();
        if max <= 0 {
            true
        } else {
            row <= max as u64
        }
    }

    // -----------------------------------------------------------------------
    // Public getters
    // -----------------------------------------------------------------------

    /// Return the header map (name -> index), if headers were configured.
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.headers.as_ref().map(|h| &h.name_to_index)
    }

    /// Return the ordered list of header names.
    pub fn header_names(&self) -> Option<&[String]> {
        self.headers.as_ref().map(|h| h.names.as_slice())
    }

    /// Return all records parsed from the input (consumes the parser).
    pub fn records(mut self) -> Result<Vec<CsvRecord>, CsvError> {
        let mut out = Vec::new();
        loop {
            match self.next_record()? {
                None => break,
                Some(rec) => {
                    if !self.use_row(self.record_number) {
                        break;
                    }
                    out.push(rec);
                }
            }
        }
        Ok(out)
    }

    /// Return the current record number (1-based, 0 before first record).
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Return the current line number.
    pub fn current_line_number(&self) -> u64 {
        self.lexer.as_ref().map(|lx| lx.current_line_number()).unwrap_or(0)
    }

    /// Return the first end-of-line string encountered.
    pub fn first_end_of_line(&self) -> Option<&str> {
        self.lexer.as_ref().and_then(|lx| lx.first_eol())
    }

    /// Return the header comment (text of any leading comment records).
    pub fn header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Return the trailer comment.
    pub fn trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    pub fn has_header_comment(&self) -> bool {
        self.header_comment.is_some()
    }

    pub fn has_trailer_comment(&self) -> bool {
        self.trailer_comment.is_some()
    }

    pub fn is_closed(&self) -> bool {
        self.lexer.is_none()
    }

    pub fn close(mut self) -> Result<(), CsvError> {
        if let Some(lx) = self.lexer.take() {
            lx.close()?;
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // count_records — fast record counting without allocating CsvRecord/Strings
    // -----------------------------------------------------------------------

    /// Count all records in the remaining input WITHOUT allocating `CsvRecord`
    /// values or field `String`s.  Produces the same count as iterating
    /// `next_record()` but avoids all per-field heap allocations.
    ///
    /// This is a performance-sensitive path used by the `perf` oracle op.
    pub fn count_records(&mut self) -> Result<u64, CsvError> {
        // Skip the header record if it was already consumed by create_headers().
        let mut count = 0u64;
        loop {
            // Reuse token; clear content in place to preserve capacity.
            self.reusable_token.reset();
            // Also clear content (reset only clears type/flags, content.clear() too)
            // — token.reset() already calls content.clear(), so capacity is kept.
            let have_record = self.next_token_sequence_count()?;
            if !have_record {
                break;
            }
            count += 1;
            self.record_number += 1;
        }
        Ok(count)
    }

    /// Inner loop for count_records: reads tokens until EoRecord/Eof,
    /// discarding field content.  Returns true if a (possibly empty) record
    /// was consumed, false at EOF with no content.
    fn next_token_sequence_count(&mut self) -> Result<bool, CsvError> {
        let mut saw_token = false;
        loop {
            self.reusable_token.reset();

            {
                let lx = match self.lexer.as_mut() {
                    Some(l) => l,
                    None => return Ok(false),
                };
                lx.next_token(&mut self.reusable_token)?;
            }

            match self.reusable_token.token_type {
                TokenType::Token => {
                    saw_token = true;
                    // Discard field value — just clear the content buffer.
                    self.reusable_token.content.clear();
                }
                TokenType::EoRecord => {
                    self.reusable_token.content.clear();
                    return Ok(true);
                }
                TokenType::Eof => {
                    let ready = self.reusable_token.is_ready;
                    self.reusable_token.content.clear();
                    return Ok(ready || saw_token);
                }
                TokenType::Invalid => {
                    let line = match &self.lexer {
                        Some(lx) => lx.current_line_number(),
                        None => 0,
                    };
                    return Err(CsvError::InvalidInput(format!(
                        "(line {}) invalid parse sequence", line
                    )));
                }
                TokenType::Comment => {
                    // Treat comment as a non-data token; skip it.
                    saw_token = false;
                    self.reusable_token.content.clear();
                    self.reusable_token.token_type = TokenType::Token;
                }
            }

            if self.reusable_token.token_type != TokenType::Token {
                break;
            }
        }
        Ok(saw_token)
    }
}

// ---------------------------------------------------------------------------
// Iterator — respects maxRows via use_row
// ---------------------------------------------------------------------------

impl Iterator for CsvParser {
    type Item = Result<CsvRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.is_closed() {
            return None;
        }

        // Check maxRows *before* parsing the next record
        self.iter_count += 1;
        if !self.use_row(self.iter_count) {
            return None;
        }

        match self.next_record() {
            Err(e) => Some(Err(e)),
            Ok(None) => None,
            Ok(Some(rec)) => Some(Ok(rec)),
        }
    }
}

// ---------------------------------------------------------------------------
// Builder for CsvParser
// ---------------------------------------------------------------------------

/// Builder for `CsvParser`.
pub struct ParserBuilder {
    format: CsvFormat,
    character_offset: u64,
    byte_offset: Option<u64>,
    record_number: u64,
    _track_bytes: bool,
}

impl ParserBuilder {
    pub fn new(format: CsvFormat) -> Self {
        ParserBuilder {
            format,
            character_offset: 0,
            byte_offset: None,
            record_number: 1,
            _track_bytes: false,
        }
    }

    pub fn set_character_offset(mut self, offset: u64) -> Self {
        self.character_offset = offset;
        self
    }

    pub fn set_byte_offset(mut self, offset: u64) -> Self {
        self.byte_offset = Some(offset);
        self
    }

    pub fn set_record_number(mut self, n: u64) -> Self {
        self.record_number = n;
        self
    }

    pub fn set_track_bytes(mut self, v: bool) -> Self {
        self._track_bytes = v;
        self
    }

    pub fn build(self, reader: Box<dyn Read>) -> Result<CsvParser, CsvError> {
        let byte_offset = self.byte_offset.unwrap_or(self.character_offset);
        CsvParser::build_from(reader, self.format, self.character_offset, byte_offset, self.record_number)
    }
}

// ---------------------------------------------------------------------------
// String helpers
// ---------------------------------------------------------------------------

/// Format a Vec<String> as Java's Arrays.toString: [a, b, c] (no quotes).
fn java_array_str(v: &[String]) -> String {
    let inner = v.join(", ");
    format!("[{}]", inner)
}

/// Trim leading and trailing ASCII control characters (≤ ' ') from `s`.
/// Matches Java CSVFormat.trim() which uses Character.isWhitespace or c <= SP.
fn trim_control(s: &str) -> String {
    s.trim_matches(|c: char| c <= ' ').to_owned()
}

/// True if `s` is null-equivalent: null, empty, or all whitespace.
/// Matches Java `CSVFormat.isBlank(String)`.
fn is_blank(s: &str) -> bool {
    s.trim().is_empty()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duplicate_header_mode::DuplicateHeaderMode;
    use crate::quote_mode::QuoteMode;

    fn default_fmt() -> CsvFormat {
        CsvFormat::default_format()
    }

    fn parse(input: &str, fmt: CsvFormat) -> CsvParser {
        CsvParser::from_str(input, fmt).unwrap()
    }

    // -----------------------------------------------------------------------
    // Basic parsing
    // -----------------------------------------------------------------------

    #[test]
    fn test_simple_two_records() {
        let mut p = parse("a,b\nc,d", default_fmt());
        let r1 = p.next_record().unwrap().unwrap();
        assert_eq!(r1.get(0), Some("a"));
        assert_eq!(r1.get(1), Some("b"));
        let r2 = p.next_record().unwrap().unwrap();
        assert_eq!(r2.get(0), Some("c"));
        assert_eq!(r2.get(1), Some("d"));
        assert!(p.next_record().unwrap().is_none());
    }

    #[test]
    fn test_record_number_increments() {
        let mut p = parse("a\nb\nc", default_fmt());
        p.next_record().unwrap();
        assert_eq!(p.record_number(), 1);
        p.next_record().unwrap();
        assert_eq!(p.record_number(), 2);
    }

    #[test]
    fn test_empty_input() {
        let mut p = parse("", default_fmt());
        assert!(p.next_record().unwrap().is_none());
    }

    // -----------------------------------------------------------------------
    // Headers from file (empty header spec)
    // -----------------------------------------------------------------------

    #[test]
    fn test_headers_from_first_record() {
        let fmt2 = {
            let mut f = CsvFormat::default_format();
            f.header = Some(vec![]);
            f
        };
        let mut p = CsvParser::from_str("x,y\n1,2", fmt2).unwrap();
        assert_eq!(p.header_names().unwrap(), &["x", "y"]);
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.get_by_name("x").unwrap(), Some("1"));
        assert_eq!(rec.get_by_name("y").unwrap(), Some("2"));
    }

    // -----------------------------------------------------------------------
    // Explicit header spec
    // -----------------------------------------------------------------------

    #[test]
    fn test_explicit_headers() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.header = Some(vec!["a".into(), "b".into()]);
            f
        };
        let mut p = CsvParser::from_str("1,2\n3,4", fmt).unwrap();
        assert_eq!(p.header_names().unwrap(), &["a", "b"]);
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.get_by_name("a").unwrap(), Some("1"));
    }

    // -----------------------------------------------------------------------
    // skipHeaderRecord
    // -----------------------------------------------------------------------

    #[test]
    fn test_skip_header_record() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.header = Some(vec!["col1".into(), "col2".into()]);
            f.skip_header_record = true;
            f
        };
        let mut p = CsvParser::from_str("ignored,row\n1,2", fmt).unwrap();
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.get_by_name("col1").unwrap(), Some("1"));
    }

    // -----------------------------------------------------------------------
    // handleNull — nullString
    // -----------------------------------------------------------------------

    #[test]
    fn test_null_string_replacement() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.null_string = Some("NULL".into());
            f
        };
        let mut p = CsvParser::from_str("a,NULL,c", fmt).unwrap();
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.get(0), Some("a"));
        assert_eq!(rec.get(1), None); // NULL replaced by None
        assert_eq!(rec.get(2), Some("c"));
    }

    #[test]
    fn test_strict_quote_mode_quoted_null_kept() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.null_string = Some("NULL".into());
            f.quote_mode = Some(QuoteMode::AllNonNull);
            f
        };
        let mut p = CsvParser::from_str("a,\"NULL\",c", fmt).unwrap();
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.get(1), Some("NULL")); // quoted NULL is kept as-is
    }

    #[test]
    fn test_strict_quote_mode_unquoted_empty_is_null() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.quote_mode = Some(QuoteMode::AllNonNull);
            f
        };
        let mut p = CsvParser::from_str("a,,c", fmt).unwrap();
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.get(1), None); // unquoted empty → null in strict mode
    }

    #[test]
    fn test_strict_quote_mode_quoted_empty_kept() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.quote_mode = Some(QuoteMode::AllNonNull);
            f
        };
        let mut p = CsvParser::from_str("a,\"\",c", fmt).unwrap();
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.get(1), Some("")); // quoted empty stays empty
    }

    // -----------------------------------------------------------------------
    // trailingDelimiter
    // -----------------------------------------------------------------------

    #[test]
    fn test_trailing_delimiter_dropped() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.trailing_delimiter = true;
            f
        };
        let mut p = CsvParser::from_str("a,b,", fmt).unwrap();
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.size(), 2);
        assert_eq!(rec.get(0), Some("a"));
        assert_eq!(rec.get(1), Some("b"));
    }

    // -----------------------------------------------------------------------
    // Comments
    // -----------------------------------------------------------------------

    #[test]
    fn test_record_with_comment() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.comment_marker = Some('#');
            f
        };
        let mut p = CsvParser::from_str("# header\na,b", fmt).unwrap();
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.get_comment(), Some("header"));
        assert_eq!(rec.get(0), Some("a"));
    }

    // -----------------------------------------------------------------------
    // Iterator / is_closed
    // -----------------------------------------------------------------------

    #[test]
    fn test_iterator() {
        let p = parse("x\ny\nz", default_fmt());
        let rows: Vec<String> = p
            .map(|r| r.unwrap().get(0).unwrap().to_owned())
            .collect();
        assert_eq!(rows, vec!["x", "y", "z"]);
    }

    #[test]
    fn test_close() {
        let p = parse("a,b", default_fmt());
        assert!(!p.is_closed());
        p.close().unwrap();
    }

    // -----------------------------------------------------------------------
    // Duplicate header enforcement
    // -----------------------------------------------------------------------

    #[test]
    fn test_duplicate_header_disallow_errors() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.header = Some(vec![]);
            f.duplicate_header_mode = DuplicateHeaderMode::Disallow;
            f
        };
        let result = CsvParser::from_str("a,a\n1,2", fmt);
        assert!(result.is_err());
    }

    #[test]
    fn test_duplicate_header_allow_all() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.header = Some(vec![]);
            f.duplicate_header_mode = DuplicateHeaderMode::AllowAll;
            f
        };
        assert!(CsvParser::from_str("a,a\n1,2", fmt).is_ok());
    }

    // -----------------------------------------------------------------------
    // Header case insensitivity
    // -----------------------------------------------------------------------

    #[test]
    fn test_ignore_header_case() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.header = Some(vec![]);
            f.ignore_header_case = true;
            f
        };
        let mut p = CsvParser::from_str("NAME,VALUE\nfoo,bar", fmt).unwrap();
        let rec = p.next_record().unwrap().unwrap();
        // lookup lowercased key
        assert_eq!(rec.get_by_name("name").unwrap(), Some("foo"));
    }

    // -----------------------------------------------------------------------
    // maxRows
    // -----------------------------------------------------------------------

    #[test]
    fn test_max_rows() {
        let fmt = {
            let mut f = CsvFormat::default_format();
            f.max_rows = 2;
            f
        };
        let p = CsvParser::from_str("a\nb\nc\nd", fmt).unwrap();
        let rows: Vec<_> = p.collect();
        assert_eq!(rows.len(), 2);
    }

    // -----------------------------------------------------------------------
    // records() convenience
    // -----------------------------------------------------------------------

    #[test]
    fn test_get_records() {
        let p = parse("a,b\nc,d\ne,f", default_fmt());
        let records = p.records().unwrap();
        assert_eq!(records.len(), 3);
    }
}
