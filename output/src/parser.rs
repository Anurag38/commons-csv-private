//! CSV Parser — faithful port of CSVParser.java (Apache Commons CSV).

use std::collections::HashMap;
use std::io::BufRead;
use std::rc::Rc;

use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvError;
use crate::format::{CsvFormat, CsvFormatBuilder};
use crate::lexer::Lexer;
use crate::quote_mode::QuoteMode;
use crate::reader::ExtendedBufferedReader;
use crate::record::{CsvRecord, Headers};
use crate::token::{Token, TokenType};

/// Trims `s` in-place if `format.trim()` is set; avoids allocating when no trim needed.
#[inline]
fn trim_into(s: String, format: &CsvFormat) -> String {
    if format.trim() {
        let trimmed = s.trim_matches(|c: char| c <= ' ');
        if trimmed.len() == s.len() { s } else { trimmed.to_string() }
    } else {
        s
    }
}

// ─── CsvParser ────────────────────────────────────────────────────────────────

/// CSV parser (mirrors CSVParser.java).
pub struct CsvParser<R: BufRead> {
    pub(crate) format: CsvFormat,
    pub(crate) lexer: Lexer<R>,
    pub(crate) record_number: u64,
    /// Shared header info for all records produced by this parser.
    pub(crate) headers: Option<Rc<Headers>>,
    pub(crate) header_comment: Option<String>,
    pub(crate) trailer_comment: Option<String>,
    /// Character offset added to lexer position (for mid-stream start).
    pub(crate) character_offset: u64,
    /// Byte offset added to lexer byte position (for mid-stream start).
    pub(crate) byte_offset: u64,
    /// Reusable token to avoid repeated allocation.
    reusable_token: Token,
}

impl<R: BufRead> CsvParser<R> {
    // ── Constructor ───────────────────────────────────────────────────────────

    /// Creates a parser from a reader and format (shortcut for the builder).
    pub fn new(reader: R, format: CsvFormat) -> Result<Self, CsvError> {
        CsvParserBuilder::new().set_format(format).build(reader)
    }

    // ── Core parsing ──────────────────────────────────────────────────────────

    /// Parses the next record from the current point in the stream.
    /// Returns `None` at end of stream.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        let mut record_values: Vec<Option<String>> = Vec::new();
        let mut comment_buf: Option<String> = None;
        let start_char_position = self.lexer.character_position() + self.character_offset;
        let start_byte_position = self.lexer.byte_position() + self.byte_offset;

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;

            // Extract token fields. Use mem::take for content to avoid cloning.
            let content = std::mem::take(&mut self.reusable_token.content);
            let is_quoted = self.reusable_token.is_quoted;
            let is_ready = self.reusable_token.is_ready;
            let tt = self.reusable_token.token_type;

            match tt {
                TokenType::Token => {
                    // addRecordValue(lastRecord=false)
                    let input = trim_into(content, &self.format);
                    // lastRecord=false: never drop trailing delimiter empty here
                    let val = self.handle_null_with(&input, is_quoted);
                    record_values.push(val);
                }
                TokenType::EoRecord => {
                    // addRecordValue(lastRecord=true)
                    let input = trim_into(content, &self.format);
                    if !(input.is_empty() && self.format.trailing_delimiter() && !is_quoted) {
                        let val = self.handle_null_with(&input, is_quoted);
                        record_values.push(val);
                    }
                    break;
                }
                TokenType::Eof => {
                    if is_ready {
                        // addRecordValue(lastRecord=true)
                        let input = trim_into(content, &self.format);
                        if !(input.is_empty() && self.format.trailing_delimiter() && !is_quoted) {
                            let val = self.handle_null_with(&input, is_quoted);
                            record_values.push(val);
                        }
                    } else if comment_buf.is_some() {
                        self.trailer_comment = comment_buf.take();
                    }
                    break;
                }
                TokenType::Invalid => {
                    return Err(CsvError::InvalidFormat(format!(
                        "(line {}) invalid parse sequence",
                        self.lexer.current_line_number()
                    )));
                }
                TokenType::Comment => {
                    match &mut comment_buf {
                        None => comment_buf = Some(content),
                        Some(buf) => {
                            buf.push('\n');
                            buf.push_str(&content);
                        }
                    }
                    // Treat as TOKEN to keep reading
                    self.reusable_token.token_type = TokenType::Token;
                }
            }

            // Continue only while token type is TOKEN (mirrors Java's do-while condition).
            if self.reusable_token.token_type != TokenType::Token {
                break;
            }
        }

        if record_values.is_empty() {
            return Ok(None);
        }

        self.record_number += 1;
        Ok(Some(CsvRecord::new(
            record_values,
            comment_buf,
            self.record_number,
            start_char_position,
            start_byte_position,
            self.headers.clone(),
        )))
    }

    // ── Header construction ───────────────────────────────────────────────────

    fn create_headers(&mut self) -> Result<Option<Rc<Headers>>, CsvError> {
        // Clone the format header list so we don't hold a borrow into self.format
        // while also calling self.next_record() below.
        let format_header: Option<Vec<String>> = self.format.headers().map(|h| h.to_vec());

        // None → no headers configured
        let format_header = match format_header {
            None => return Ok(None),
            Some(fh) => fh,
        };

        // Build the header_record as Vec<Option<String>>
        let header_record: Vec<Option<String>> = if format_header.is_empty() {
            // Read the first record from the file as headers.
            match self.next_record()? {
                None => Vec::new(),
                Some(rec) => {
                    self.header_comment = rec.comment().map(|s| s.to_string());
                    rec.values().to_vec()
                }
            }
        } else {
            // Explicit headers; optionally skip the first data record.
            if self.format.skip_header_record() {
                if let Some(rec) = self.next_record()? {
                    self.header_comment = rec.comment().map(|s| s.to_string());
                }
            }
            format_header.iter().map(|s| Some(s.clone())).collect()
        };

        // Build name→index map from header_record.
        let ignore_case = self.format.ignore_header_case();
        let allow_missing = self.format.allow_missing_column_names();
        let dup_mode = self.format.duplicate_header_mode();

        // header_map stores ORIGINAL-CASE keys (mirrors Java TreeMap(CASE_INSENSITIVE_ORDER)
        // which stores original-case keys). For duplicate detection when ignoreHeaderCase,
        // we use a separate lowercase fold index.
        let mut header_map: HashMap<String, usize> = HashMap::new();
        // Case-fold index: lowercase_key → index, used only when ignore_case=true for
        // duplicate detection and last-occurrence tracking.
        let mut fold_index: HashMap<String, usize> = HashMap::new();
        let mut header_names: Vec<String> = Vec::new();
        // Track whether a blank header has already been seen (for duplicate detection).
        let mut observed_missing = false;

        for (i, header_opt) in header_record.iter().enumerate() {
            let header: Option<&str> = header_opt.as_deref();
            // isBlank(header): true if None, or the trimmed string is empty.
            let blank_header = header.map(|s| s.trim().is_empty()).unwrap_or(true);

            if blank_header && !allow_missing {
                return Err(CsvError::MissingColumnName(format!(
                    "A header name is missing in {:?}",
                    header_record
                )));
            }

            // Determine the fold key for duplicate detection.
            let fold_key: Option<String> = header.map(|s| {
                if ignore_case { s.to_lowercase() } else { s.to_string() }
            });

            // Check for duplicates using the fold_index (or header_map when ignore_case=false).
            let contains_header = if blank_header {
                observed_missing
            } else if ignore_case {
                fold_key.as_deref().map(|k| fold_index.contains_key(k)).unwrap_or(false)
            } else {
                fold_key.as_deref().map(|k| header_map.contains_key(k)).unwrap_or(false)
            };
            let duplicates_allowed = dup_mode == DuplicateHeaderMode::AllowAll;
            let empty_dups_allowed = dup_mode == DuplicateHeaderMode::AllowEmpty;
            if contains_header && !duplicates_allowed && !(blank_header && empty_dups_allowed) {
                return Err(CsvError::DuplicateHeader(format!(
                    "The header contains a duplicate name: \"{}\" in {:?}. \
                     If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                    header.unwrap_or(""),
                    header_record
                )));
            }
            observed_missing |= blank_header;

            // Only add non-null headers to the map and names list.
            // (mirrors Java: `if (header != null) { headerMap.put(header, i); ... }`)
            if let Some(orig) = header {
                // Always store ORIGINAL-CASE key in header_map so header_map() exposes
                // original-case keys (mirrors Java TreeMap(CASE_INSENSITIVE_ORDER)).
                // Last occurrence overwrites: when ignore_case, we must remove the
                // prior original-case entry before inserting the new one.
                if ignore_case {
                    if let Some(fk) = fold_key.as_deref() {
                        if fold_index.contains_key(fk) {
                            // Remove the previous original-case key for this fold key.
                            let old_key = header_names
                                .iter()
                                .rev()
                                .find(|n| n.to_lowercase() == fk)
                                .cloned();
                            if let Some(k) = old_key {
                                header_map.remove(&k);
                            }
                        }
                        fold_index.insert(fk.to_string(), i);
                    }
                }
                header_map.insert(orig.to_string(), i);
                header_names.push(orig.to_string());
            }
        }

        Ok(Some(Rc::new(Headers::new(header_map, header_names))))
    }

    // ── Null / strict-quote handling ──────────────────────────────────────────

    /// Mirrors CSVParser.handleNull().
    fn handle_null_with(&self, input: &str, is_quoted: bool) -> Option<String> {
        let null_string = self.format.null_string();
        let strict = self.is_strict_quote_mode();
        let matches_null = null_string.map(|ns| ns == input).unwrap_or(false);
        if matches_null {
            // nullString match: in strict mode a quoted value is kept as-is
            if strict && is_quoted {
                Some(input.to_string())
            } else {
                None
            }
        } else if strict && null_string.is_none() && input.is_empty() && !is_quoted {
            // Empty unquoted field in strict mode → null
            None
        } else {
            Some(input.to_string())
        }
    }

    fn is_strict_quote_mode(&self) -> bool {
        matches!(
            self.format.quote_mode(),
            Some(QuoteMode::AllNonNull) | Some(QuoteMode::NonNumeric)
        )
    }

    // ── Public API ────────────────────────────────────────────────────────────

    /// Returns an iterator over records.
    pub fn records(&mut self) -> CsvRecordIter<'_, R> {
        CsvRecordIter {
            parser: self,
            record_count: 0,
        }
    }

    /// Reads and returns all records.
    pub fn get_records(&mut self) -> Result<Vec<CsvRecord>, CsvError> {
        let mut out = Vec::new();
        loop {
            let max = self.format.max_rows();
            if max > 0 && out.len() as i64 >= max {
                break;
            }
            match self.next_record()? {
                None => break,
                Some(rec) => out.push(rec),
            }
        }
        Ok(out)
    }

    /// Returns the format used by this parser.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    /// Returns the header map (column name → index), if any.
    /// Keys are always stored in ORIGINAL case (even when ignoreHeaderCase is enabled).
    pub fn header_map(&self) -> Option<&std::collections::HashMap<String, usize>> {
        self.headers.as_ref().map(|h| &h.map)
    }

    /// Returns the header names in declaration order, if any.
    pub fn header_names(&self) -> Option<&[String]> {
        self.headers.as_ref().map(|h| h.names.as_slice())
    }

    /// Returns the header comment string, if any.
    pub fn header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Returns the trailer comment string, if any.
    pub fn trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Returns the current record number (records parsed so far).
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the current character position in the input.
    pub fn character_position(&self) -> u64 {
        self.lexer.character_position() + self.character_offset
    }

    /// Returns the current line number in the input.
    pub fn current_line_number(&self) -> u64 {
        self.lexer.current_line_number()
    }

    /// Returns whether the first end-of-line sequence has been recorded.
    pub fn first_end_of_line(&self) -> Option<&str> {
        self.lexer.first_eol()
    }

    /// Returns true if the lexer is closed.
    pub fn is_closed(&self) -> bool {
        self.lexer.is_closed()
    }

    /// Closes the underlying reader (no-op in this Rust implementation; drop handles cleanup).
    pub fn close(self) -> Result<(), CsvError> {
        Ok(())
    }
}

// ─── CsvRecordIter ────────────────────────────────────────────────────────────

/// Iterator over CSV records (respects max_rows if set).
pub struct CsvRecordIter<'a, R: BufRead> {
    parser: &'a mut CsvParser<R>,
    record_count: i64,
}

impl<'a, R: BufRead> Iterator for CsvRecordIter<'a, R> {
    type Item = Result<CsvRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.parser.is_closed() {
            return None;
        }
        let max = self.parser.format.max_rows();
        if max > 0 && self.record_count >= max {
            return None;
        }
        match self.parser.next_record() {
            Err(e) => Some(Err(e)),
            Ok(None) => None,
            Ok(Some(rec)) => {
                self.record_count += 1;
                Some(Ok(rec))
            }
        }
    }
}

// ─── CsvParserBuilder ─────────────────────────────────────────────────────────

/// Builder for CsvParser (mirrors CSVParser.Builder in Java).
pub struct CsvParserBuilder {
    format: Option<CsvFormat>,
    character_offset: u64,
    byte_offset: i64,
    record_number: u64,
    track_bytes: bool,
}

impl Default for CsvParserBuilder {
    fn default() -> Self {
        CsvParserBuilder {
            format: None,
            character_offset: 0,
            byte_offset: -1,
            record_number: 1,
            track_bytes: false,
        }
    }
}

impl CsvParserBuilder {
    pub fn new() -> Self {
        CsvParserBuilder::default()
    }

    pub fn set_format(mut self, format: CsvFormat) -> Self {
        self.format = Some(format);
        self
    }

    pub fn set_character_offset(mut self, offset: u64) -> Self {
        self.character_offset = offset;
        self
    }

    pub fn set_byte_offset(mut self, offset: i64) -> Self {
        self.byte_offset = offset;
        self
    }

    pub fn set_record_number(mut self, n: u64) -> Self {
        self.record_number = n;
        self
    }

    pub fn set_track_bytes(mut self, v: bool) -> Self {
        self.track_bytes = v;
        self
    }

    pub fn build<R: BufRead>(self, reader: R) -> Result<CsvParser<R>, CsvError> {
        let fmt = self.format.unwrap_or_else(|| CsvFormatBuilder::default().get());
        let ext_reader = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(fmt.clone(), ext_reader);

        // Java: byteOffset = builder.byteOffset != -1 ? builder.byteOffset : builder.characterOffset
        let byte_offset = if self.byte_offset != -1 {
            self.byte_offset as u64
        } else {
            self.character_offset
        };

        // Java: recordNumber = builder.recordNumber - 1  (we increment before returning each record)
        let record_number = self.record_number.saturating_sub(1);

        let mut parser = CsvParser {
            format: fmt,
            lexer,
            record_number,
            headers: None,
            header_comment: None,
            trailer_comment: None,
            character_offset: self.character_offset,
            byte_offset,
            reusable_token: Token::new(),
        };

        // createHeaders() may call nextRecord() to read the header line.
        // Save and restore record_number so that the header row does not count
        // towards the record numbers exposed to callers (mirrors Java CSVParser).
        let rn_before = parser.record_number;
        parser.headers = parser.create_headers()?;
        parser.record_number = rn_before;

        Ok(parser)
    }
}

// ─── Unit tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use crate::format::CsvFormatBuilder;

    fn parser_from(input: &str) -> CsvParser<Cursor<Vec<u8>>> {
        let fmt = CsvFormatBuilder::default().get();
        CsvParser::new(Cursor::new(input.as_bytes().to_vec()), fmt).unwrap()
    }

    fn parser_with(input: &str, fmt: CsvFormat) -> CsvParser<Cursor<Vec<u8>>> {
        CsvParser::new(Cursor::new(input.as_bytes().to_vec()), fmt).unwrap()
    }

    #[test]
    fn test_empty_input() {
        let mut p = parser_from("");
        let recs = p.get_records().unwrap();
        assert!(recs.is_empty());
    }

    #[test]
    fn test_single_record() {
        let mut p = parser_from("a,b,c");
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get(0), Some("a"));
        assert_eq!(recs[0].get(1), Some("b"));
        assert_eq!(recs[0].get(2), Some("c"));
    }

    #[test]
    fn test_two_records() {
        let mut p = parser_from("a,b\nc,d");
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].get(0), Some("a"));
        assert_eq!(recs[1].get(0), Some("c"));
    }

    #[test]
    fn test_record_numbers() {
        let mut p = parser_from("a\nb\nc");
        let recs = p.get_records().unwrap();
        assert_eq!(recs[0].record_number(), 1);
        assert_eq!(recs[1].record_number(), 2);
        assert_eq!(recs[2].record_number(), 3);
    }

    #[test]
    fn test_quoted_field() {
        let mut p = parser_from("\"hello world\",b");
        let recs = p.get_records().unwrap();
        assert_eq!(recs[0].get(0), Some("hello world"));
        assert_eq!(recs[0].get(1), Some("b"));
    }

    #[test]
    fn test_header_from_file() {
        let fmt = CsvFormatBuilder::default()
            .set_header(Some(vec![]))
            .get();
        let mut p = parser_with("name,age\nAlice,30\nBob,25", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].get_by_name("name").unwrap(), Some("Alice"));
        assert_eq!(recs[0].get_by_name("age").unwrap(), Some("30"));
    }

    #[test]
    fn test_explicit_headers() {
        let fmt = CsvFormatBuilder::default()
            .set_header(Some(vec!["x".to_string(), "y".to_string()]))
            .get();
        let mut p = parser_with("1,2\n3,4", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].get_by_name("x").unwrap(), Some("1"));
        assert_eq!(recs[1].get_by_name("y").unwrap(), Some("4"));
    }

    #[test]
    fn test_skip_header_record() {
        let fmt = CsvFormatBuilder::default()
            .set_header(Some(vec!["x".to_string(), "y".to_string()]))
            .set_skip_header_record(true)
            .get();
        let mut p = parser_with("name,age\nAlice,30", fmt);
        let recs = p.get_records().unwrap();
        // The first line ("name,age") is skipped as the header record.
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get_by_name("x").unwrap(), Some("Alice"));
    }

    #[test]
    fn test_comment_in_record() {
        let fmt = CsvFormatBuilder::default()
            .set_comment_marker(Some('#'))
            .get();
        let mut p = parser_with("# a comment\na,b", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].comment(), Some("a comment"));
    }

    #[test]
    fn test_trailing_delimiter() {
        let fmt = CsvFormatBuilder::default()
            .set_trailing_delimiter(true)
            .get();
        let mut p = parser_with("a,b,\nc,d,", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs[0].size(), 2);
        assert_eq!(recs[0].get(0), Some("a"));
        assert_eq!(recs[0].get(1), Some("b"));
    }

    #[test]
    fn test_null_string() {
        let fmt = CsvFormatBuilder::default()
            .set_null_string(Some("NULL".to_string()))
            .get();
        let mut p = parser_with("a,NULL,c", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs[0].get(0), Some("a"));
        assert_eq!(recs[0].get(1), None);
        assert_eq!(recs[0].get(2), Some("c"));
    }

    #[test]
    fn test_trim() {
        let fmt = CsvFormatBuilder::default()
            .set_trim(true)
            .get();
        let mut p = parser_with("  a  ,  b  ", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs[0].get(0), Some("a"));
        assert_eq!(recs[0].get(1), Some("b"));
    }

    #[test]
    fn test_trailer_comment() {
        let fmt = CsvFormatBuilder::default()
            .set_comment_marker(Some('#'))
            .get();
        let mut p = parser_with("a,b\n# trailer", fmt);
        // consume all records first
        while p.next_record().unwrap().is_some() {}
        // After exhausting, the trailer comment should be set.
        assert_eq!(p.trailer_comment(), Some("trailer"));
    }

    #[test]
    fn test_max_rows() {
        let fmt = CsvFormatBuilder::default()
            .set_max_rows(2)
            .get();
        let mut p = parser_with("a\nb\nc\nd", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 2);
    }

    #[test]
    fn test_records_iterator() {
        let mut p = parser_from("x,y\n1,2");
        let collected: Vec<_> = p.records().map(|r| r.unwrap()).collect();
        assert_eq!(collected.len(), 2);
    }

    #[test]
    fn test_builder_record_number() {
        let fmt = CsvFormatBuilder::default().get();
        let mut p = CsvParserBuilder::new()
            .set_format(fmt)
            .set_record_number(5)
            .build(Cursor::new(b"a,b\n".to_vec()))
            .unwrap();
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.record_number(), 5);
    }

    /// Criterion 3: ignoreHeaderCase stores ORIGINAL-CASE keys, not lowercased.
    /// Java TreeMap(CASE_INSENSITIVE_ORDER) stores original-case keys and compares
    /// case-insensitively; header_map() must expose original-case keys.
    #[test]
    fn test_header_case_original_keys() {
        // Auto-detect headers from first row with mixed case.
        let fmt = CsvFormatBuilder::default()
            .set_header(Some(vec![]))          // auto-detect from first record
            .set_ignore_header_case(true)
            .get();
        let mut p = parser_with("Name,AGE,City\nAlice,30,NY", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 1);

        // header_map() must return the original-case keys.
        let hmap = p.header_map().expect("should have header map");
        assert!(hmap.contains_key("Name"),  "expected original-case key 'Name'");
        assert!(hmap.contains_key("AGE"),   "expected original-case key 'AGE'");
        assert!(hmap.contains_key("City"),  "expected original-case key 'City'");
        // Must NOT have lowercased versions.
        assert!(!hmap.contains_key("name"), "must not contain lowercased key 'name'");
        assert!(!hmap.contains_key("age"),  "must not contain lowercased key 'age'");
        assert!(!hmap.contains_key("city"), "must not contain lowercased key 'city'");

        // header_names() also exposes original-case names.
        let names = p.header_names().expect("should have header names");
        assert_eq!(names, &["Name", "AGE", "City"]);
    }

    /// Criterion 5: strict-quote-null test — AllNonNull mode.
    /// In AllNonNull/NonNumeric mode (is_strict_quote_mode=true):
    ///   unquoted empty → None (null)
    ///   quoted empty ("") → Some("") (empty string, NOT null)
    #[test]
    fn test_strict_quote_null_all_non_null() {
        let fmt = CsvFormatBuilder::default()
            .set_quote_mode(Some(crate::quote_mode::QuoteMode::AllNonNull))
            .get();
        // Three fields: unquoted empty, quoted empty, normal value.
        let mut p = parser_with(",\"\",value", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 1);
        // Unquoted empty field → null: get() returns None (flatten: Option<Option<String>> → None).
        assert_eq!(recs[0].get(0), None, "unquoted empty should be null (None) in AllNonNull mode");
        // Quoted empty field → Some("") (not null): get() returns Some("").
        assert_eq!(recs[0].get(1), Some(""), "quoted empty should be empty string Some(\"\") in AllNonNull mode");
        // Normal value.
        assert_eq!(recs[0].get(2), Some("value"));
    }
}
