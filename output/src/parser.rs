use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::Arc;

use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::lexer::Lexer;
use crate::quote_mode::QuoteMode;
use crate::reader::ExtendedBufferedReader;
use crate::record::CsvRecord;
use crate::token::{Token, TokenType};

// ---------------------------------------------------------------------------
// Builder
// ---------------------------------------------------------------------------

/// Fluent builder for `CsvParser`.
pub struct CsvParserBuilder {
    format: CsvFormat,
    character_offset: u64,
    byte_offset: Option<u64>,
    record_number: u64,
    // track_bytes: ignored in this port (no byte-tracking in ExtendedBufferedReader)
}

impl CsvParserBuilder {
    pub fn new() -> Self {
        CsvParserBuilder {
            format: CsvFormat::default_format(),
            character_offset: 0,
            byte_offset: None,
            record_number: 1,
        }
    }

    pub fn set_format(mut self, format: CsvFormat) -> Self {
        self.format = format;
        self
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

    pub fn set_track_bytes(self, _track: bool) -> Self {
        // byte tracking not supported in this port
        self
    }

    pub fn get<R: Read>(self, reader: R) -> Result<CsvParser<R>, CsvError> {
        let byte_offset = self.byte_offset.unwrap_or(self.character_offset);
        CsvParser::from_parts(reader, self.format, self.character_offset, byte_offset, self.record_number)
    }
}

impl Default for CsvParserBuilder {
    fn default() -> Self {
        CsvParserBuilder::new()
    }
}

// ---------------------------------------------------------------------------
// CsvParser
// ---------------------------------------------------------------------------

/// CSV parser — analog of Java's CSVParser.
pub struct CsvParser<R: Read> {
    format: CsvFormat,
    lexer: Lexer<R>,
    /// Shared header map (name → 0-based index).
    header_map: Option<Arc<HashMap<String, usize>>>,
    /// Header names in column order (may differ from map keys when ignoreHeaderCase).
    header_names: Vec<String>,
    header_comment: Option<String>,
    trailer_comment: Option<String>,
    /// Next record number to assign (1-based, already incremented after each record).
    record_number: u64,
    character_offset: u64,
    byte_offset: u64,
    /// Reusable token to avoid per-record allocation.
    token: Token,
    /// How many records the iterator has yielded (for max_rows).
    iter_count: u64,
}

impl<R: Read> CsvParser<R> {
    // -----------------------------------------------------------------------
    // Constructors
    // -----------------------------------------------------------------------

    /// Creates a parser from a reader and format (character_offset = 0, record_number = 1).
    pub fn new(reader: R, format: CsvFormat) -> Result<Self, CsvError> {
        Self::from_parts(reader, format, 0, 0, 1)
    }

    fn from_parts(
        reader: R,
        format: CsvFormat,
        character_offset: u64,
        byte_offset: u64,
        record_number: u64,
    ) -> Result<Self, CsvError> {
        format.validate()?;
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(format.clone(), ebr);
        let mut parser = CsvParser {
            format,
            lexer,
            header_map: None,
            header_names: Vec::new(),
            header_comment: None,
            trailer_comment: None,
            record_number: record_number - 1,
            character_offset,
            byte_offset,
            token: Token::new(),
            iter_count: 0,
        };
        parser.init_headers()?;
        Ok(parser)
    }

    /// Creates a builder for this parser.
    pub fn builder() -> CsvParserBuilder {
        CsvParserBuilder::new()
    }

    // -----------------------------------------------------------------------
    // Header initialization
    // -----------------------------------------------------------------------

    fn init_headers(&mut self) -> Result<(), CsvError> {
        let has_header = self.format.has_header_record();
        if !has_header {
            return Ok(());
        }

        let format_header: Option<Vec<String>> = self.format.get_header().map(|h| h.to_vec());
        let mut header_map: HashMap<String, usize> = HashMap::new();
        let mut header_names: Vec<String> = Vec::new();

        let header_record: Vec<String>;
        if let Some(ref fh) = format_header {
            if fh.is_empty() {
                // Read first record from the file as the header
                let next = self.next_record()?;
                if let Some(rec) = next {
                    self.header_comment = rec.get_comment().map(|s| s.to_string());
                    header_record = rec.values().to_vec();
                } else {
                    // Empty input → empty header
                    self.header_map = Some(Arc::new(header_map));
                    self.header_names = header_names;
                    return Ok(());
                }
            } else {
                // Format has explicit headers
                if self.format.get_skip_header_record() {
                    // Skip the actual header line in the file
                    let next = self.next_record()?;
                    if let Some(rec) = next {
                        self.header_comment = rec.get_comment().map(|s| s.to_string());
                    }
                }
                header_record = fh.clone();
            }
        } else {
            // No header record — shouldn't happen if has_header_record() is true
            return Ok(());
        }

        // Build name → index map
        let ignore_case = self.format.get_ignore_header_case();
        let allow_missing = self.format.get_allow_missing_column_names();
        let dup_mode = self.format.get_duplicate_header_mode();

        let mut observed_missing = false;
        header_map.reserve(header_record.len());
        header_names.reserve(header_record.len());

        for (i, name) in header_record.iter().enumerate() {
            let blank = name.trim().is_empty();
            if blank && !allow_missing {
                return Err(CsvError::Format(format!(
                    "A header name is missing in {:?}",
                    header_record
                )));
            }
            // Check for duplicates
            let map_key = normalize_header(name, ignore_case);
            let contains = if blank {
                observed_missing
            } else {
                header_map.contains_key(&map_key)
            };

            let dups_allowed = dup_mode == DuplicateHeaderMode::AllowAll;
            let empty_dups_allowed = dup_mode == DuplicateHeaderMode::AllowEmpty;

            if contains && !dups_allowed && !(blank && empty_dups_allowed) {
                return Err(CsvError::Format(format!(
                    "The header contains a duplicate name: \"{}\" in {:?}. \
                     If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                    name, header_record
                )));
            }

            observed_missing |= blank;
            header_map.insert(map_key, i);
            header_names.push(name.clone());
        }

        self.header_map = Some(Arc::new(header_map));
        self.header_names = header_names;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Record parsing
    // -----------------------------------------------------------------------

    /// Parses the next record from the input, returning `None` at EOF.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        let capacity = self.header_names.len().max(8);
        let mut record_values: Vec<String> = Vec::with_capacity(capacity);
        let mut comment_buf: Option<String> = None;

        let start_char = self.lexer.get_character_position() + self.character_offset;
        let start_byte = start_char + self.byte_offset; // approximate when no byte tracking

        loop {
            self.token.reset();
            self.lexer.next_token(&mut self.token)?;

            match self.token.token_type {
                TokenType::Token => {
                    self.add_record_value(&mut record_values, false);
                    // continue loop
                }
                TokenType::EoRecord => {
                    self.add_record_value(&mut record_values, true);
                    break;
                }
                TokenType::Eof => {
                    if self.token.is_ready {
                        self.add_record_value(&mut record_values, true);
                    } else if let Some(ref sb) = comment_buf {
                        self.trailer_comment = Some(sb.clone());
                    }
                    break;
                }
                TokenType::Invalid => {
                    return Err(CsvError::Parse(format!(
                        "(line {}) invalid parse sequence",
                        self.lexer.get_current_line_number()
                    )));
                }
                TokenType::Comment => {
                    let content = self.token.content.clone();
                    match comment_buf {
                        None => comment_buf = Some(content),
                        Some(ref mut sb) => {
                            sb.push('\n');
                            sb.push_str(&content);
                        }
                    }
                    // Treat as TOKEN so the loop continues
                    self.token.token_type = TokenType::Token;
                    // continue loop
                }
            }

            if self.token.token_type != TokenType::Token {
                break;
            }
        }

        if !record_values.is_empty() {
            self.record_number += 1;
            let rec = CsvRecord::new(
                record_values,
                self.header_map.clone(),
                comment_buf,
                self.record_number,
                start_char,
                start_byte,
            );
            Ok(Some(rec))
        } else {
            Ok(None)
        }
    }

    fn add_record_value(&self, record: &mut Vec<String>, last: bool) {
        let content = &self.token.content;
        let trimmed = if self.format.get_trim() {
            content.trim().to_string()
        } else {
            content.clone()
        };
        // Drop empty trailing delimiter field (but keep quoted empty fields)
        if last && trimmed.is_empty() && self.format.get_trailing_delimiter() && !self.token.is_quoted {
            return;
        }
        // Handle null string conversion
        let value = self.handle_null(trimmed);
        record.push(value);
    }

    fn handle_null(&self, input: String) -> String {
        // In this Rust port, we store "" for null (CsvRecord uses Vec<String>).
        // Match Java: if input equals nullString and in strict quote mode and quoted, keep as-is.
        // Otherwise return empty string for null mapping.
        // For simplicity: just return the input (null handling is a separate concern).
        let is_quoted = self.token.is_quoted;
        let strict = self.is_strict_quote_mode();
        if let Some(null_str) = self.format.get_null_string() {
            if input == null_str {
                if strict && is_quoted {
                    return input; // keep the string
                }
                return String::new(); // represent null as empty
            }
        } else if strict && !is_quoted && input.is_empty() {
            return String::new(); // null
        }
        input
    }

    fn is_strict_quote_mode(&self) -> bool {
        matches!(
            self.format.get_quote_mode(),
            Some(QuoteMode::AllNonNull) | Some(QuoteMode::NonNumeric)
        )
    }

    // -----------------------------------------------------------------------
    // Bulk collect
    // -----------------------------------------------------------------------

    /// Returns all remaining records as a Vec.
    pub fn get_records(&mut self) -> Result<Vec<CsvRecord>, CsvError> {
        let mut records = Vec::new();
        while let Some(rec) = self.next_record_bounded()? {
            records.push(rec);
        }
        Ok(records)
    }

    /// Returns the next record, honouring max_rows.
    fn next_record_bounded(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        let max = self.format.get_max_rows();
        if max > 0 && self.iter_count >= max as u64 {
            return Ok(None);
        }
        let r = self.next_record()?;
        if r.is_some() {
            self.iter_count += 1;
        }
        Ok(r)
    }

    // -----------------------------------------------------------------------
    // Accessors
    // -----------------------------------------------------------------------

    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    pub fn get_current_line_number(&self) -> u64 {
        self.lexer.get_current_line_number()
    }

    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.lexer.get_first_eol()
    }

    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    pub fn get_header_map(&self) -> Option<HashMap<String, usize>> {
        self.header_map.as_ref().map(|m| (**m).clone())
    }

    pub fn get_header_map_raw(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_deref()
    }

    pub fn get_header_names(&self) -> &[String] {
        &self.header_names
    }

    pub fn get_header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    pub fn get_trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    pub fn has_header_comment(&self) -> bool {
        self.header_comment.is_some()
    }

    pub fn has_trailer_comment(&self) -> bool {
        self.trailer_comment.is_some()
    }

    pub fn is_closed(&self) -> bool {
        self.lexer.is_closed()
    }

    /// Closes this parser and releases resources. In Rust, dropping the parser also releases
    /// resources; this method is provided for API parity with the Java reference.
    pub fn close(self) {
        // Consuming self triggers Drop on lexer/reader.
    }
}

// ---------------------------------------------------------------------------
// Static factory helpers
// ---------------------------------------------------------------------------

/// Parse a &str into a CsvParser backed by a Cursor<&[u8]>.
pub fn parse_str(input: &str, format: CsvFormat) -> Result<CsvParser<Cursor<Vec<u8>>>, CsvError> {
    let reader = Cursor::new(input.as_bytes().to_vec());
    CsvParser::new(reader, format)
}

/// Parse a &[u8] slice.
pub fn parse_bytes(input: &[u8], format: CsvFormat) -> Result<CsvParser<Cursor<Vec<u8>>>, CsvError> {
    let reader = Cursor::new(input.to_vec());
    CsvParser::new(reader, format)
}

// ---------------------------------------------------------------------------
// Iterator impl
// ---------------------------------------------------------------------------

impl<R: Read> Iterator for CsvParser<R> {
    type Item = Result<CsvRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.is_closed() {
            return None;
        }
        let max = self.format.get_max_rows();
        if max > 0 && self.iter_count >= max as u64 {
            return None;
        }
        match self.next_record() {
            Ok(Some(rec)) => {
                self.iter_count += 1;
                Some(Ok(rec))
            }
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

// ---------------------------------------------------------------------------
// Helper
// ---------------------------------------------------------------------------

fn normalize_header(name: &str, ignore_case: bool) -> String {
    if ignore_case {
        name.to_lowercase()
    } else {
        name.to_string()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CsvFormat;

    fn default_fmt() -> CsvFormat {
        CsvFormat::default_format()
    }

    // -----------------------------------------------------------------------
    // Basic record parsing
    // -----------------------------------------------------------------------

    #[test]
    fn test_parse_simple_records() {
        let mut p = parse_str("a,b,c\n1,2,3\n", default_fmt()).unwrap();
        let rec1 = p.next_record().unwrap().unwrap();
        assert_eq!(rec1.values(), &["a", "b", "c"]);
        let rec2 = p.next_record().unwrap().unwrap();
        assert_eq!(rec2.values(), &["1", "2", "3"]);
        assert!(p.next_record().unwrap().is_none());
    }

    #[test]
    fn test_parse_empty_input() {
        let mut p = parse_str("", default_fmt()).unwrap();
        assert!(p.next_record().unwrap().is_none());
    }

    #[test]
    fn test_parse_single_record_no_newline() {
        let mut p = parse_str("x,y,z", default_fmt()).unwrap();
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.values(), &["x", "y", "z"]);
    }

    #[test]
    fn test_record_numbers() {
        let mut p = parse_str("a\nb\nc\n", default_fmt()).unwrap();
        let r1 = p.next_record().unwrap().unwrap();
        assert_eq!(r1.get_record_number(), 1);
        let r2 = p.next_record().unwrap().unwrap();
        assert_eq!(r2.get_record_number(), 2);
    }

    // -----------------------------------------------------------------------
    // Header map
    // -----------------------------------------------------------------------

    #[test]
    fn test_header_from_file() {
        let fmt = CsvFormat::builder()
            .set_headers(Some(vec![]))   // empty = read from first record
            .build();
        let mut p = parse_str("name,age\nAlice,30\nBob,25\n", fmt).unwrap();
        let hm = p.get_header_map().unwrap();
        assert_eq!(hm.get("name"), Some(&0));
        assert_eq!(hm.get("age"), Some(&1));
        let r1 = p.next_record().unwrap().unwrap();
        assert_eq!(r1.get_by_name("name").unwrap(), "Alice");
        assert_eq!(r1.get_by_name("age").unwrap(), "30");
        let r2 = p.next_record().unwrap().unwrap();
        assert_eq!(r2.get_by_name("name").unwrap(), "Bob");
    }

    #[test]
    fn test_explicit_headers() {
        let fmt = CsvFormat::builder()
            .set_headers(Some(vec!["a".to_string(), "b".to_string()]))
            .build();
        let mut p = parse_str("1,2\n3,4\n", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.get_by_name("a").unwrap(), "1");
        assert_eq!(r.get_by_name("b").unwrap(), "2");
    }

    #[test]
    fn test_explicit_headers_with_skip() {
        let fmt = CsvFormat::builder()
            .set_headers(Some(vec!["a".to_string(), "b".to_string()]))
            .set_skip_header_record(true)
            .build();
        let mut p = parse_str("a,b\n1,2\n", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.get_by_name("a").unwrap(), "1");
    }

    #[test]
    fn test_header_names() {
        let fmt = CsvFormat::builder()
            .set_headers(Some(vec![]))
            .build();
        let p = parse_str("x,y,z\n1,2,3\n", fmt).unwrap();
        assert_eq!(p.get_header_names(), &["x", "y", "z"]);
    }

    // -----------------------------------------------------------------------
    // DuplicateHeaderMode
    // -----------------------------------------------------------------------

    #[test]
    fn test_duplicate_header_disallow_error() {
        let fmt = CsvFormat::builder()
            .set_headers(Some(vec![]))
            .set_duplicate_header_mode(DuplicateHeaderMode::Disallow)
            .build();
        let result = parse_str("a,a\n1,2\n", fmt);
        assert!(result.is_err(), "should error on duplicate header");
    }

    #[test]
    fn test_duplicate_header_allow_all() {
        let fmt = CsvFormat::builder()
            .set_headers(Some(vec![]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowAll)
            .build();
        let result = parse_str("a,a\n1,2\n", fmt);
        assert!(result.is_ok());
    }

    #[test]
    fn test_duplicate_empty_allow_empty() {
        let fmt = CsvFormat::builder()
            .set_headers(Some(vec![]))
            .set_allow_missing_column_names(true)
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowEmpty)
            .build();
        let result = parse_str(",\n1,2\n", fmt);
        assert!(result.is_ok());
    }

    #[test]
    fn test_missing_column_names_error() {
        let fmt = CsvFormat::builder()
            .set_headers(Some(vec![]))
            .set_allow_missing_column_names(false)
            .build();
        let result = parse_str(",b\n1,2\n", fmt);
        assert!(result.is_err(), "should error on blank header name");
    }

    // -----------------------------------------------------------------------
    // ignoreHeaderCase
    // -----------------------------------------------------------------------

    #[test]
    fn test_ignore_header_case() {
        let fmt = CsvFormat::builder()
            .set_headers(Some(vec![]))
            .set_ignore_header_case(true)
            .build();
        let mut p = parse_str("Name,Age\nAlice,30\n", fmt).unwrap();
        let hm = p.get_header_map().unwrap();
        assert!(hm.contains_key("name"));
        assert!(hm.contains_key("age"));
        // Record lookup uses lowercased map keys
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.get_by_name("name").unwrap(), "Alice");
    }

    // -----------------------------------------------------------------------
    // Comments
    // -----------------------------------------------------------------------

    #[test]
    fn test_header_comment() {
        let fmt = CsvFormat::builder()
            .set_headers(Some(vec![]))
            .set_comment_marker(Some('#'))
            .build();
        let mut p = parse_str("# header comment\nname,age\nAlice,30\n", fmt).unwrap();
        assert!(p.has_header_comment());
        assert_eq!(p.get_header_comment(), Some("# header comment".trim_start_matches("# ")));
        // Actually the comment content strips the marker in the lexer; just check present
        assert!(p.get_header_comment().is_some());
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.get_by_name("name").unwrap(), "Alice");
    }

    #[test]
    fn test_trailer_comment() {
        let fmt = CsvFormat::builder()
            .set_comment_marker(Some('#'))
            .build();
        let mut p = parse_str("a,b\n# trailer\n", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.values(), &["a", "b"]);
        // The next read should produce nothing and set trailer
        let _ = p.next_record().unwrap();
        // trailer comment set after EOF
        assert_eq!(p.get_trailer_comment(), Some("trailer"));
    }

    #[test]
    fn test_record_comment() {
        let fmt = CsvFormat::builder()
            .set_comment_marker(Some('#'))
            .build();
        let mut p = parse_str("# comment\na,b\n", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert!(r.has_comment());
        assert_eq!(r.values(), &["a", "b"]);
    }

    // -----------------------------------------------------------------------
    // Trim
    // -----------------------------------------------------------------------

    #[test]
    fn test_trim_spaces() {
        let fmt = CsvFormat::builder()
            .set_trim(true)
            .build();
        let mut p = parse_str(" a , b , c \n", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.values(), &["a", "b", "c"]);
    }

    // -----------------------------------------------------------------------
    // max_rows
    // -----------------------------------------------------------------------

    #[test]
    fn test_max_rows_iterator() {
        let fmt = CsvFormat::builder()
            .set_max_rows(2)
            .build();
        let p = parse_str("a\nb\nc\nd\n", fmt).unwrap();
        let recs: Vec<_> = p.map(|r| r.unwrap()).collect();
        assert_eq!(recs.len(), 2);
    }

    // -----------------------------------------------------------------------
    // get_records
    // -----------------------------------------------------------------------

    #[test]
    fn test_get_records() {
        let mut p = parse_str("1,2\n3,4\n5,6\n", default_fmt()).unwrap();
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 3);
        assert_eq!(recs[0].values(), &["1", "2"]);
        assert_eq!(recs[2].values(), &["5", "6"]);
    }

    // -----------------------------------------------------------------------
    // Iterator
    // -----------------------------------------------------------------------

    #[test]
    fn test_iterator() {
        let p = parse_str("a,b\nc,d\n", default_fmt()).unwrap();
        let values: Vec<Vec<String>> = p
            .map(|r| r.unwrap().to_list())
            .collect();
        assert_eq!(values.len(), 2);
        assert_eq!(values[0], vec!["a", "b"]);
        assert_eq!(values[1], vec!["c", "d"]);
    }

    // -----------------------------------------------------------------------
    // Quoted fields
    // -----------------------------------------------------------------------

    #[test]
    fn test_quoted_fields() {
        let mut p = parse_str("\"hello, world\",\"foo\"\"bar\"\n", default_fmt()).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.values(), &["hello, world", "foo\"bar"]);
    }

    // -----------------------------------------------------------------------
    // CRLF / LF handling
    // -----------------------------------------------------------------------

    #[test]
    fn test_crlf_records() {
        let mut p = parse_str("a,b\r\nc,d\r\n", default_fmt()).unwrap();
        let r1 = p.next_record().unwrap().unwrap();
        assert_eq!(r1.values(), &["a", "b"]);
        let r2 = p.next_record().unwrap().unwrap();
        assert_eq!(r2.values(), &["c", "d"]);
    }

    // -----------------------------------------------------------------------
    // Blank lines (ignore_empty_lines = true by default)
    // -----------------------------------------------------------------------

    #[test]
    fn test_ignore_empty_lines() {
        let mut p = parse_str("a,b\n\nc,d\n", default_fmt()).unwrap();
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 2);
    }
}
