use std::collections::HashMap;
use std::io::{BufRead, Cursor};

use crate::constants;
use crate::csv_exception::CsvError;
use crate::csv_format::{default_format, CsvFormat};
use crate::csv_record::CsvRecord;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::extended_buffered_reader::ExtendedBufferedReader;
use crate::lexer::Lexer;
use crate::quote_mode::QuoteMode;
use crate::token::{Token, TokenType};

/// Header information based on name and position.
struct Headers {
    /// Maps header name → column index (0-based). None if no header was configured.
    header_map: Option<HashMap<String, usize>>,
    /// Header names in column order (original case).
    header_names: Vec<String>,
}

/// Builder for [`CsvParser`].
pub struct Builder {
    format: Option<CsvFormat>,
    character_offset: u64,
    record_number: u64,
}

impl Builder {
    pub fn new() -> Self {
        Builder {
            format: None,
            character_offset: 0,
            record_number: 1,
        }
    }

    pub fn set_format(mut self, format: CsvFormat) -> Self {
        self.format = Some(format);
        self
    }

    pub fn set_character_offset(mut self, offset: u64) -> Self {
        self.character_offset = offset;
        self
    }

    pub fn set_record_number(mut self, n: u64) -> Self {
        self.record_number = n;
        self
    }

    pub fn build_from_reader<R: BufRead>(self, reader: R) -> Result<CsvParser<R>, CsvError> {
        CsvParser::from_builder(self, reader)
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

/// CSV parser — ports `CSVParser.java`.
///
/// Generic over the underlying reader type `R`.
pub struct CsvParser<R: BufRead> {
    format: CsvFormat,
    lexer: Lexer<R>,
    headers: Headers,
    record_list: Vec<String>,
    record_number: u64,
    character_offset: u64,
    reusable_token: Token,
    header_comment: Option<String>,
    trailer_comment: Option<String>,
    /// Tracks whether the underlying stream has been exhausted.
    eof_reached: bool,
    /// Row counter used by the iterator (for max_rows support).
    iterator_record_count: u64,
}

impl<R: BufRead> CsvParser<R> {
    fn from_builder(builder: Builder, reader: R) -> Result<Self, CsvError> {
        let format = builder.format.unwrap_or_else(|| default_format().clone());
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(&format, ebr);
        let character_offset = builder.character_offset;
        let record_number = builder.record_number.saturating_sub(1);

        let mut parser = CsvParser {
            format,
            lexer,
            headers: Headers {
                header_map: None,
                header_names: Vec::new(),
            },
            record_list: Vec::new(),
            record_number,
            character_offset,
            reusable_token: Token::new(),
            header_comment: None,
            trailer_comment: None,
            eof_reached: false,
            iterator_record_count: 0,
        };
        parser.headers = parser.create_headers()?;
        Ok(parser)
    }


    fn header_key(&self, name: &str) -> String {
        if self.format.get_ignore_header_case() {
            name.to_lowercase()
        } else {
            name.to_string()
        }
    }

    fn create_headers(&mut self) -> Result<Headers, CsvError> {
        let format_header = self.format.get_header().map(|h| h.to_vec());
        if format_header.is_none() {
            return Ok(Headers {
                header_map: None,
                header_names: Vec::new(),
            });
        }
        let format_header = format_header.unwrap();
        let mut header_map: HashMap<String, usize> = HashMap::new();
        let header_record: Vec<String>;

        if format_header.is_empty() {
            // Read header from the first line
            match self.next_record()? {
                Some(rec) => {
                    header_record = rec.values().iter().cloned().collect();
                    self.header_comment = rec.comment().map(|s| s.to_string());
                }
                None => {
                    header_record = Vec::new();
                }
            }
        } else {
            if self.format.get_skip_header_record() {
                if let Some(rec) = self.next_record()? {
                    self.header_comment = rec.comment().map(|s| s.to_string());
                }
            }
            header_record = format_header;
        }

        let mut header_names: Vec<String> = Vec::new();
        let mut observed_missing = false;

        for (i, header) in header_record.iter().enumerate() {
            let blank = header.trim().is_empty();
            if blank && !self.format.get_allow_missing_column_names() {
                return Err(CsvError::message(format!(
                    "A header name is missing in {:?}",
                    header_record
                )));
            }
            let key = if blank {
                String::new()
            } else {
                self.header_key(header)
            };
            let contains_header = if blank {
                observed_missing
            } else {
                header_map.contains_key(&key)
            };
            let dup_mode = self
                .format
                .get_duplicate_header_mode()
                .unwrap_or(DuplicateHeaderMode::AllowAll);
            let duplicates_allowed = dup_mode == DuplicateHeaderMode::AllowAll;
            let empty_dups_allowed = dup_mode == DuplicateHeaderMode::AllowEmpty;
            if contains_header && !duplicates_allowed && !(blank && empty_dups_allowed) {
                return Err(CsvError::message(format!(
                    "The header contains a duplicate name: \"{}\" in {:?}. \
                     If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                    header, header_record
                )));
            }
            observed_missing |= blank;
            // Use first occurrence (Java: `Integer.valueOf(i)` → same key keeps first value via
            // LinkedHashMap; our HashMap will get .entry().or_insert() to preserve first)
            header_map.entry(key).or_insert(i);
            header_names.push(header.clone());
        }

        Ok(Headers {
            header_map: Some(header_map),
            header_names,
        })
    }

    fn add_record_value(&mut self, last_record: bool) {
        let input = if self.format.get_trim() {
            self.reusable_token.content.trim().to_string()
        } else {
            self.reusable_token.content.clone()
        };
        // Drop trailing-delimiter empty field only if it is not a quoted empty ""
        if last_record
            && input.is_empty()
            && self.format.get_trailing_delimiter()
            && !self.reusable_token.is_quoted
        {
            return;
        }
        let value = self.handle_null(&input);
        self.record_list.push(value.unwrap_or_default());
    }

    fn handle_null(&self, input: &str) -> Option<String> {
        let is_quoted = self.reusable_token.is_quoted;
        let null_string = self.format.get_null_string();
        let strict = self.is_strict_quote_mode();
        if let Some(ns) = null_string {
            if input == ns {
                // In strict mode, a quoted field matching nullString keeps its value
                if strict && is_quoted {
                    return Some(input.to_string());
                }
                return None;
            }
        }
        // In strict mode, an unquoted empty field without a nullString is None
        if strict && null_string.is_none() && input.is_empty() && !is_quoted {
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

    /// Parses the next record from the stream.
    ///
    /// Returns `Ok(None)` at end of stream.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        self.record_list.clear();
        let mut sb: Option<String> = None;
        let start_char_position = self.lexer.get_character_position() + self.character_offset;
        // Use char position for byte position as well (Rust EBR tracks chars, not bytes)
        let start_byte_position = start_char_position;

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
                    self.eof_reached = true;
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    } else if let Some(comment) = sb.take() {
                        self.trailer_comment = Some(comment);
                    }
                    break;
                }
                TokenType::Invalid => {
                    return Err(CsvError::message(format!(
                        "(line {}) invalid parse sequence",
                        self.get_current_line_number()
                    )));
                }
                TokenType::Comment => {
                    match sb {
                        None => sb = Some(self.reusable_token.content.clone()),
                        Some(ref mut s) => {
                            s.push(constants::LF);
                            s.push_str(&self.reusable_token.content);
                        }
                    }
                    // Re-mark type as Token so the outer loop continues (mirrors Java's
                    // `reusableToken.type = TOKEN`)
                    self.reusable_token.token_type = TokenType::Token;
                    continue;
                }
            }

            // Continue only if we got a TOKEN (more fields on same line)
            if self.reusable_token.token_type != TokenType::Token {
                break;
            }
        }

        if self.record_list.is_empty() {
            return Ok(None);
        }

        self.record_number += 1;
        let record = self.build_record(
            sb,
            self.record_number,
            start_char_position,
            start_byte_position,
        );
        Ok(Some(record))
    }

    fn build_record(
        &self,
        comment: Option<String>,
        record_number: u64,
        char_pos: u64,
        byte_pos: u64,
    ) -> CsvRecord {
        let values: Vec<String> = self.record_list.clone();
        let header_map = self.headers.header_map.as_ref().map(|_| {
            // Build original-case keyed map from header_names; also add lowercase keys
            // when ignore_header_case is active so lookup by any case works.
            let mut out: HashMap<String, usize> = HashMap::new();
            for (i, name) in self.headers.header_names.iter().enumerate() {
                out.entry(name.clone()).or_insert(i);
            }
            if self.format.get_ignore_header_case() {
                for (i, name) in self.headers.header_names.iter().enumerate() {
                    out.entry(name.to_lowercase()).or_insert(i);
                }
            }
            out
        });
        CsvRecord::new(values, header_map, comment, record_number, char_pos, byte_pos)
    }

    /// Returns all remaining records as a `Vec`.
    pub fn get_records(&mut self) -> Result<Vec<CsvRecord>, CsvError> {
        let mut result = Vec::new();
        while let Some(rec) = self.next_record()? {
            result.push(rec);
        }
        Ok(result)
    }

    /// Returns the current line number in the input stream.
    pub fn get_current_line_number(&self) -> u64 {
        self.lexer.get_current_line_number()
    }

    /// Returns the first end-of-line string encountered in the stream.
    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.lexer.get_first_eol()
    }

    /// Returns the header comment (the comment appearing before the header record), if any.
    pub fn get_header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Returns the trailer comment (comment after the last record), if any.
    pub fn get_trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Returns a copy of the header map (column name → 0-based index), or `None` if no header.
    pub fn get_header_map(&self) -> Option<HashMap<String, usize>> {
        self.headers.header_map.as_ref().map(|_| {
            let mut out: HashMap<String, usize> = HashMap::new();
            for (i, name) in self.headers.header_names.iter().enumerate() {
                out.entry(name.clone()).or_insert(i);
            }
            out
        })
    }

    /// Returns the list of header names in column order (read-only slice).
    pub fn get_header_names(&self) -> &[String] {
        &self.headers.header_names
    }

    /// Returns the current record number (number of records parsed so far).
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Tests whether the underlying stream has been fully consumed.
    pub fn is_closed(&self) -> bool {
        self.eof_reached
    }

    fn use_row(&self, row_count: u64) -> bool {
        let max = self.format.get_max_rows();
        max <= 0 || row_count <= max as u64
    }
}

impl<R: BufRead> Iterator for CsvParser<R> {
    type Item = Result<CsvRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.is_closed() {
            return None;
        }
        self.iterator_record_count += 1;
        if !self.use_row(self.iterator_record_count) {
            return None;
        }
        match self.next_record() {
            Ok(Some(rec)) => Some(Ok(rec)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

/// Parses a CSV string with the given format, returning a parser over an in-memory buffer.
pub fn parse_str(input: &str, format: CsvFormat) -> Result<CsvParser<Cursor<Vec<u8>>>, CsvError> {
    let reader = Cursor::new(input.as_bytes().to_vec());
    Builder::new().set_format(format).build_from_reader(reader)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_format::Builder as FmtBuilder;

    fn default_fmt() -> CsvFormat {
        default_format().clone()
    }

    fn parse_str_records(input: &str) -> Vec<Vec<String>> {
        let parser = parse_str(input, default_fmt()).unwrap();
        parser
            .filter_map(|r| r.ok())
            .map(|r| r.values().to_vec())
            .collect()
    }

    // ---- basic parsing ----

    #[test]
    fn test_empty_input() {
        let records = parse_str_records("");
        assert!(records.is_empty());
    }

    #[test]
    fn test_single_record_single_field() {
        let records = parse_str_records("hello");
        assert_eq!(records, vec![vec!["hello"]]);
    }

    #[test]
    fn test_single_record_multiple_fields() {
        let records = parse_str_records("a,b,c");
        assert_eq!(records, vec![vec!["a", "b", "c"]]);
    }

    #[test]
    fn test_two_records() {
        let records = parse_str_records("a,b\nc,d");
        assert_eq!(records, vec![vec!["a", "b"], vec!["c", "d"]]);
    }

    #[test]
    fn test_three_records_crlf() {
        let records = parse_str_records("x,y\r\nz,w\r\n1,2");
        assert_eq!(records, vec![vec!["x", "y"], vec!["z", "w"], vec!["1", "2"]]);
    }

    #[test]
    fn test_quoted_field_with_comma() {
        let records = parse_str_records("\"a,b\",c");
        assert_eq!(records, vec![vec!["a,b", "c"]]);
    }

    #[test]
    fn test_empty_quoted_field() {
        let records = parse_str_records("\"\",b");
        assert_eq!(records, vec![vec!["", "b"]]);
    }

    #[test]
    fn test_empty_fields() {
        let records = parse_str_records(",,");
        assert_eq!(records, vec![vec!["", "", ""]]);
    }

    #[test]
    fn test_ignores_empty_lines_by_default() {
        let records = parse_str_records("a,b\n\nc,d");
        assert_eq!(records, vec![vec!["a", "b"], vec!["c", "d"]]);
    }

    // ---- record numbers ----

    #[test]
    fn test_record_numbers_sequential() {
        let mut parser = parse_str("a\nb\nc", default_fmt()).unwrap();
        let rec1 = parser.next_record().unwrap().unwrap();
        assert_eq!(rec1.record_number(), 1);
        let rec2 = parser.next_record().unwrap().unwrap();
        assert_eq!(rec2.record_number(), 2);
        let rec3 = parser.next_record().unwrap().unwrap();
        assert_eq!(rec3.record_number(), 3);
        assert!(parser.next_record().unwrap().is_none());
    }

    // ---- headers from first row ----

    #[test]
    fn test_header_from_first_row() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec![]))
            .build()
            .unwrap();
        let mut parser = parse_str("name,age\nAlice,30\nBob,25", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.get_by_name("name").unwrap(), "Alice");
        assert_eq!(rec.get_by_name("age").unwrap(), "30");
        let rec2 = parser.next_record().unwrap().unwrap();
        assert_eq!(rec2.get_by_name("name").unwrap(), "Bob");
    }

    #[test]
    fn test_explicit_header_names() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec!["col1".to_string(), "col2".to_string()]))
            .build()
            .unwrap();
        let mut parser = parse_str("x,y", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.get_by_name("col1").unwrap(), "x");
        assert_eq!(rec.get_by_name("col2").unwrap(), "y");
    }

    #[test]
    fn test_explicit_headers_no_skip() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec!["a".to_string(), "b".to_string()]))
            .build()
            .unwrap();
        let records: Vec<_> = parse_str("1,2\n3,4", fmt)
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].get_by_name("a").unwrap(), "1");
    }

    #[test]
    fn test_skip_header_record() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec!["a".to_string(), "b".to_string()]))
            .set_skip_header_record(true)
            .build()
            .unwrap();
        let records: Vec<_> = parse_str("h1,h2\n1,2", fmt)
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();
        // skip_header_record skips the first data row when explicit header given
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].get_by_name("a").unwrap(), "1");
    }

    // ---- get_records ----

    #[test]
    fn test_get_records() {
        let mut parser = parse_str("a,b\nc,d", default_fmt()).unwrap();
        let records = parser.get_records().unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].get(0), "a");
        assert_eq!(records[1].get(0), "c");
    }

    // ---- header map and names ----

    #[test]
    fn test_get_header_map() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec![]))
            .build()
            .unwrap();
        let parser = parse_str("x,y,z\n1,2,3", fmt).unwrap();
        let map = parser.get_header_map().unwrap();
        assert_eq!(*map.get("x").unwrap(), 0);
        assert_eq!(*map.get("y").unwrap(), 1);
        assert_eq!(*map.get("z").unwrap(), 2);
    }

    #[test]
    fn test_get_header_names() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec![]))
            .build()
            .unwrap();
        let parser = parse_str("a,b,c\n", fmt).unwrap();
        assert_eq!(parser.get_header_names(), &["a", "b", "c"]);
    }

    #[test]
    fn test_no_header_map_is_none() {
        let parser = parse_str("a,b", default_fmt()).unwrap();
        assert!(parser.get_header_map().is_none());
    }

    // ---- DuplicateHeaderMode ----

    #[test]
    fn test_duplicate_header_disallow_errors() {
        // CsvFormat.build() validates explicit headers; if that passes, the parser must also reject.
        let build_result = FmtBuilder::new()
            .set_headers(Some(vec!["a".to_string(), "a".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::Disallow)
            .build();
        match build_result {
            Err(_) => {} // format itself rejected the duplicate — correct
            Ok(fmt) => {
                let result = parse_str("1,2", fmt);
                assert!(result.is_err(), "parser should reject duplicate headers");
            }
        }
    }

    #[test]
    fn test_duplicate_header_allow_all() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec!["a".to_string(), "a".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowAll)
            .build()
            .unwrap();
        let result = parse_str("1,2", fmt);
        assert!(result.is_ok());
    }

    #[test]
    fn test_duplicate_header_allow_empty() {
        // Empty/blank duplicates allowed under AllowEmpty
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec!["".to_string(), "".to_string(), "a".to_string()]))
            .set_allow_missing_column_names(true)
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowEmpty)
            .build()
            .unwrap();
        let result = parse_str("1,2,3", fmt);
        assert!(result.is_ok());
    }

    #[test]
    fn test_duplicate_non_empty_header_disallowed_with_allow_empty() {
        // CsvFormat.build() may also reject this; either path must fail.
        let build_result = FmtBuilder::new()
            .set_headers(Some(vec!["x".to_string(), "x".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowEmpty)
            .build();
        match build_result {
            Err(_) => {} // format itself rejected it — correct
            Ok(fmt) => {
                let result = parse_str("1,2", fmt);
                assert!(result.is_err(), "parser should reject non-empty duplicate headers");
            }
        }
    }

    // ---- comments ----

    #[test]
    fn test_comment_lines_skipped() {
        let fmt = FmtBuilder::new()
            .set_comment_marker_char('#')
            .build()
            .unwrap();
        let mut parser = parse_str("# comment\na,b", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.get(0), "a");
        assert_eq!(rec.comment(), Some("comment"));
    }

    #[test]
    fn test_trailer_comment() {
        let fmt = FmtBuilder::new()
            .set_comment_marker_char('#')
            .build()
            .unwrap();
        let mut parser = parse_str("a,b\n# trailer", fmt).unwrap();
        let _rec = parser.next_record().unwrap().unwrap();
        let _end = parser.next_record().unwrap();
        assert_eq!(parser.get_trailer_comment(), Some("trailer"));
    }

    // ---- null string ----

    #[test]
    fn test_null_string_replaced_with_empty() {
        let fmt = FmtBuilder::new()
            .set_null_string(Some("NULL"))
            .build()
            .unwrap();
        let mut parser = parse_str("a,NULL,b", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        // handle_null returns None → stored as "" in CsvRecord
        assert_eq!(rec.get(1), "");
    }

    // ---- ignore header case ----

    #[test]
    fn test_ignore_header_case() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec![]))
            .set_ignore_header_case(true)
            .build()
            .unwrap();
        let mut parser = parse_str("Name,Age\nAlice,30", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        // Both original and lowercase key should work
        assert_eq!(rec.get_by_name("Name").unwrap(), "Alice");
        assert_eq!(rec.get_by_name("name").unwrap(), "Alice");
    }

    // ---- line number tracking ----

    #[test]
    fn test_get_current_line_number() {
        let mut parser = parse_str("a\nb\nc", default_fmt()).unwrap();
        parser.next_record().unwrap();
        assert!(parser.get_current_line_number() >= 1);
    }

    // ---- iterator ----

    #[test]
    fn test_iterator_basic() {
        let parser = parse_str("a,b\nc,d", default_fmt()).unwrap();
        let records: Vec<_> = parser.filter_map(|r| r.ok()).collect();
        assert_eq!(records.len(), 2);
    }

    #[test]
    fn test_iterator_with_headers() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec![]))
            .build()
            .unwrap();
        let parser = parse_str("name,score\nAlice,100\nBob,90", fmt).unwrap();
        let records: Vec<_> = parser.filter_map(|r| r.ok()).collect();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].get_by_name("name").unwrap(), "Alice");
        assert_eq!(records[1].get_by_name("score").unwrap(), "90");
    }

    // ---- positions ----

    #[test]
    fn test_record_character_position() {
        let mut parser = parse_str("ab,cd\nef,gh", default_fmt()).unwrap();
        let rec1 = parser.next_record().unwrap().unwrap();
        assert_eq!(rec1.character_position(), 0);
        let rec2 = parser.next_record().unwrap().unwrap();
        // Second record starts after "ab,cd\n" = 6 chars
        assert!(rec2.character_position() > 0);
    }

    // ---- get_records round-trip ----

    #[test]
    fn test_get_records_semicolon_delimiter() {
        let fmt = FmtBuilder::new()
            .set_delimiter_char(';')
            .build()
            .unwrap();
        let mut parser = parse_str("a;b;c\n1;2;3", fmt).unwrap();
        let records = parser.get_records().unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].get(1), "b");
        assert_eq!(records[1].get(2), "3");
    }

    // ---- is_closed ----

    #[test]
    fn test_not_closed_initially() {
        let parser = parse_str("a", default_fmt()).unwrap();
        assert!(!parser.is_closed());
    }

    #[test]
    fn test_closed_after_exhausted() {
        let mut parser = parse_str("a", default_fmt()).unwrap();
        parser.next_record().unwrap();
        parser.next_record().unwrap(); // triggers EOF
        assert!(parser.is_closed());
    }

    // ---- missing column name ----

    #[test]
    fn test_missing_column_name_disallowed_by_default() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec!["".to_string(), "b".to_string()]))
            .build()
            .unwrap();
        let result = parse_str("1,2", fmt);
        assert!(result.is_err());
    }

    #[test]
    fn test_missing_column_name_allowed() {
        let fmt = FmtBuilder::new()
            .set_headers(Some(vec!["".to_string(), "b".to_string()]))
            .set_allow_missing_column_names(true)
            .build()
            .unwrap();
        let result = parse_str("1,2", fmt);
        assert!(result.is_ok());
    }

    // ---- multiline quoted ----

    #[test]
    fn test_multiline_quoted_field() {
        let fmt = FmtBuilder::new()
            .set_lenient_eof(true)
            .build()
            .unwrap();
        let mut parser = parse_str("\"line1\nline2\",b", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.get(0), "line1\nline2");
        assert_eq!(rec.get(1), "b");
    }

    // ---- RFC4180 format ----

    #[test]
    fn test_rfc4180_basic() {
        use crate::csv_format::rfc4180_format;
        let mut parser = parse_str("a,b\r\nc,d", rfc4180_format().clone()).unwrap();
        let records = parser.get_records().unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].get(0), "a");
        assert_eq!(records[1].get(1), "d");
    }

    // ---- get_first_end_of_line ----

    #[test]
    fn test_first_eol_lf() {
        let mut parser = parse_str("a\nb", default_fmt()).unwrap();
        parser.next_record().unwrap();
        assert_eq!(parser.get_first_end_of_line(), Some("\n"));
    }

    #[test]
    fn test_first_eol_crlf() {
        let mut parser = parse_str("a\r\nb", default_fmt()).unwrap();
        parser.next_record().unwrap();
        assert_eq!(parser.get_first_end_of_line(), Some("\r\n"));
    }

    // ---- max_rows ----

    #[test]
    fn test_max_rows_limits_iterator() {
        let fmt = FmtBuilder::new()
            .set_max_rows(2)
            .build()
            .unwrap();
        let parser = parse_str("a\nb\nc\nd", fmt).unwrap();
        let records: Vec<_> = parser.filter_map(|r| r.ok()).collect();
        assert_eq!(records.len(), 2);
    }

    // ---- trim ----

    #[test]
    fn test_trim_option() {
        let fmt = FmtBuilder::new()
            .set_trim(true)
            .build()
            .unwrap();
        let mut parser = parse_str(" a , b ", fmt).unwrap();
        let rec = parser.next_record().unwrap().unwrap();
        assert_eq!(rec.get(0), "a");
        assert_eq!(rec.get(1), "b");
    }
}
