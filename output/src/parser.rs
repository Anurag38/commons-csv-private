// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! CSV parser — reads `CSVRecord`s from a reader.
//!
//! Ported from `org.apache.commons.csv.CSVParser`.

use std::collections::HashMap;
use std::io::{self, Cursor, Read};
use std::sync::Arc;
use crate::format::CSVFormat;
use crate::lexer::Lexer;
use crate::reader::ExtendedBufferedReader;
use crate::record::CSVRecord;
use crate::token::{Token, TokenType};
use crate::{CsvError, Result};

/// Parses CSV input into `CSVRecord`s.
///
/// Implements `Iterator<Item = Result<CSVRecord>>` for convenient iteration.
pub struct CSVParser<R: Read> {
    format: CSVFormat,
    lexer: Lexer<R>,
    /// Shared header map passed to each record (None if no header was configured).
    header_map: Option<Arc<HashMap<String, usize>>>,
    /// Header names in column order (mirrors the Arc map's insertion order).
    header_names: Vec<String>,
    /// Offset to add to lexer.char_position() to compute a record's character position.
    character_offset: i64,
    /// The last record number that was assigned (starts at `record_number - 1`).
    record_number: i64,
    /// Re-usable accumulator for the current record's field values.
    record_list: Vec<Option<String>>,
    /// Re-usable token (avoid allocation on each call).
    reusable_token: Token,
}

impl<R: Read> CSVParser<R> {
    // -----------------------------------------------------------------------
    // Static factory methods
    // -----------------------------------------------------------------------

    /// Parses the given reader with `format`.
    pub fn parse(reader: R, format: CSVFormat) -> Result<CSVParser<R>> {
        CSVParser::new(reader, format, 0, 1)
    }

    // -----------------------------------------------------------------------
    // Constructors
    // -----------------------------------------------------------------------

    /// Creates a new `CSVParser` reading from `reader` with `format`,
    /// starting at `character_offset` with `record_number` as the initial record counter.
    pub fn new(reader: R, format: CSVFormat, character_offset: i64, record_number: i64) -> Result<CSVParser<R>> {
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(format.clone(), ebr);
        let mut parser = CSVParser {
            format,
            lexer,
            header_map: None,
            header_names: Vec::new(),
            character_offset,
            // Java: this.recordNumber = recordNumber - 1
            record_number: record_number - 1,
            record_list: Vec::new(),
            reusable_token: Token::new(),
        };
        parser.initialize_header()?;
        Ok(parser)
    }

    // -----------------------------------------------------------------------
    // Header initialization
    // -----------------------------------------------------------------------

    fn initialize_header(&mut self) -> Result<()> {
        let format_header = match self.format.get_header() {
            None => return Ok(()),
            Some(h) => h.to_vec(),
        };

        let ignore_case = self.format.get_ignore_header_case();
        let allow_missing = self.format.get_allow_missing_column_names();

        // Determine the header record
        let header_record: Vec<String> = if format_header.is_empty() {
            // Read header from the first line of input
            match self.next_record()? {
                None => Vec::new(),
                Some(rec) => rec
                    .values()
                    .iter()
                    .map(|v| v.clone().unwrap_or_default())
                    .collect(),
            }
        } else {
            if self.format.get_skip_header_record() {
                self.next_record()?;
            }
            format_header
        };

        // Build name → index mapping (always store original-case keys)
        let mut map: HashMap<String, usize> = HashMap::new();
        // Auxiliary set for case-insensitive duplicate detection when ignore_case is set
        let mut seen_lower: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut names_ordered: Vec<String> = Vec::new();
        for (i, header) in header_record.iter().enumerate() {
            let empty_header = header.trim().is_empty();
            // Duplicate detection
            let is_dup = if ignore_case {
                let lower = header.to_lowercase();
                let dup = seen_lower.contains(&lower);
                if !dup {
                    seen_lower.insert(lower);
                }
                dup
            } else {
                map.contains_key(header.as_str())
            };
            if is_dup && (!empty_header || !allow_missing) {
                return Err(CsvError::InvalidFormat(format!(
                    "The header contains a duplicate name: \"{}\" in {:?}",
                    header, header_record
                )));
            }
            if !is_dup {
                map.insert(header.clone(), i);
            }
            names_ordered.push(header.clone());
        }

        self.header_names = names_ordered;
        if !map.is_empty() {
            self.header_map = Some(Arc::new(map));
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Core record parsing
    // -----------------------------------------------------------------------

    fn add_record_value(&mut self, last_record: bool) {
        let input = self.reusable_token.content.clone();
        let input_clean = if self.format.get_trim() {
            input.trim().to_string()
        } else {
            input
        };
        // Skip trailing-delimiter empty last field
        if last_record && input_clean.is_empty() && self.format.get_trailing_delimiter() {
            return;
        }
        let value = match self.format.get_null_string() {
            Some(ns) if input_clean == ns => None,
            _ => Some(input_clean),
        };
        self.record_list.push(value);
    }

    /// Parses the next record from the current point in the stream.
    /// Returns `None` at EOF (empty input or trailing newline with no data).
    fn next_record(&mut self) -> Result<Option<CSVRecord>> {
        self.record_list.clear();
        let mut comment_buf: Option<String> = None;
        let start_char_position = self.lexer.char_position() + self.character_offset;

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
                    }
                }
                TokenType::Invalid => {
                    return Err(CsvError::Io(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("(line {}) invalid parse sequence", self.lexer.current_line_number()),
                    )));
                }
                TokenType::Comment => {
                    match &mut comment_buf {
                        None => {
                            comment_buf = Some(self.reusable_token.content.clone());
                        }
                        Some(buf) => {
                            buf.push('\n');
                            buf.push_str(&self.reusable_token.content);
                        }
                    }
                    // Set token type to TOKEN so the loop continues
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
        let comment = comment_buf;
        let values = std::mem::take(&mut self.record_list);
        let record = CSVRecord::new(
            values,
            self.header_map.clone(),
            comment,
            start_char_position,
            self.record_number,
            self.format.get_ignore_header_case(),
        );
        Ok(Some(record))
    }

    // -----------------------------------------------------------------------
    // Methods
    // -----------------------------------------------------------------------

    /// Closes this parser and the underlying reader.
    pub fn close(&mut self) -> io::Result<()> {
        self.lexer.close()
    }

    /// Returns the current line number in the input stream.
    pub fn current_line_number(&self) -> i64 {
        self.lexer.current_line_number()
    }

    /// Returns the first end-of-line sequence seen in the input, or `None`.
    pub fn first_end_of_line(&self) -> Option<&str> {
        self.lexer.first_eol()
    }

    /// Returns the header map (header name → column index), or `None`.
    pub fn header_map(&self) -> Option<HashMap<String, usize>> {
        self.header_map.as_ref().map(|arc| {
            // Arc now holds original-case keys; return a copy
            arc.as_ref().clone()
        })
    }

    /// Returns the current record number (number of records returned so far).
    pub fn record_number(&self) -> i64 {
        self.record_number
    }

    /// Reads and returns all remaining records.
    pub fn records(&mut self) -> Result<Vec<CSVRecord>> {
        let mut result = Vec::new();
        while let Some(rec) = self.next_record()? {
            result.push(rec);
        }
        Ok(result)
    }

    /// Returns `true` if this parser has been closed.
    pub fn is_closed(&self) -> bool {
        self.lexer.is_closed()
    }
}

/// Convenience: parse a `&str` with the given format.
pub fn parse_str(s: &str, format: CSVFormat) -> Result<CSVParser<Cursor<Vec<u8>>>> {
    let bytes = s.as_bytes().to_vec();
    CSVParser::new(Cursor::new(bytes), format, 0, 1)
}

impl<R: Read> Iterator for CSVParser<R> {
    type Item = Result<CSVRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.is_closed() {
            return None;
        }
        match self.next_record() {
            Ok(Some(rec)) => Some(Ok(rec)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CSVFormat;

    fn parse(s: &str) -> CSVParser<Cursor<Vec<u8>>> {
        parse_str(s, CSVFormat::default()).unwrap()
    }

    #[test]
    fn test_basic_parse() {
        let mut p = parse("a,b,c\n1,2,3");
        let r1 = p.next_record().unwrap().unwrap();
        assert_eq!(r1.values(), &[Some("a".to_string()), Some("b".to_string()), Some("c".to_string())]);
        assert_eq!(r1.record_number(), 1);
        let r2 = p.next_record().unwrap().unwrap();
        assert_eq!(r2.values()[0], Some("1".to_string()));
        assert_eq!(r2.record_number(), 2);
        assert!(p.next_record().unwrap().is_none());
    }

    #[test]
    fn test_record_number() {
        let mut p = parse("a\nb\nc");
        let r1 = p.next().unwrap().unwrap();
        assert_eq!(r1.record_number(), 1);
        let r2 = p.next().unwrap().unwrap();
        assert_eq!(r2.record_number(), 2);
    }

    #[test]
    fn test_comment() {
        let fmt = CSVFormat::default().with_comment_marker('#');
        let mut p = parse_str("# my comment\na,b", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.comment(), Some("my comment"));
        assert_eq!(r.values()[0], Some("a".to_string()));
    }

    #[test]
    fn test_header_auto() {
        let fmt = CSVFormat::default().with_header(vec![]);
        let mut p = parse_str("name,age\nAlice,30", fmt).unwrap();
        let hm = p.header_map().unwrap();
        assert_eq!(hm["name"], 0);
        assert_eq!(hm["age"], 1);
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.values()[0], Some("Alice".to_string()));
    }

    #[test]
    fn test_header_explicit() {
        let fmt = CSVFormat::default().with_header(vec!["x".to_string(), "y".to_string()]);
        let mut p = parse_str("1,2\n3,4", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.values()[0], Some("1".to_string()));
    }

    #[test]
    fn test_header_skip() {
        let fmt = CSVFormat::default()
            .with_header(vec!["name".to_string()])
            .with_skip_header_record(true);
        let mut p = parse_str("name\nAlice", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.values()[0], Some("Alice".to_string()));
    }

    #[test]
    fn test_header_duplicate_error() {
        let fmt = CSVFormat::default().with_header(vec![]);
        let result = parse_str("a,a\n1,2", fmt);
        assert!(result.is_err());
        let msg = format!("{}", result.err().unwrap());
        assert!(msg.contains("The header contains a duplicate name"), "got: {}", msg);
    }

    #[test]
    fn test_header_allow_missing_empty() {
        let fmt = CSVFormat::default()
            .with_header(vec![])
            .with_allow_missing_column_names(true);
        // Empty headers (empty string) should be allowed
        let result = parse_str(",b\n1,2", fmt);
        assert!(result.is_ok());
    }

    #[test]
    fn test_trim() {
        let fmt = CSVFormat::default().with_trim(true);
        let mut p = parse_str(" a , b ", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.values()[0], Some("a".to_string()));
        assert_eq!(r.values()[1], Some("b".to_string()));
    }

    #[test]
    fn test_null_string() {
        let fmt = CSVFormat::default().with_null_string("NULL");
        let mut p = parse_str("a,NULL,b", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.values()[0], Some("a".to_string()));
        assert_eq!(r.values()[1], None);
        assert_eq!(r.values()[2], Some("b".to_string()));
    }

    #[test]
    fn test_trailing_delimiter() {
        let fmt = CSVFormat::default().with_trailing_delimiter(true);
        let mut p = parse_str("a,b,\n", fmt).unwrap();
        let r = p.next_record().unwrap().unwrap();
        assert_eq!(r.size(), 2);
    }

    #[test]
    fn test_get_records() {
        let mut p = parse("a\nb\nc");
        let recs = p.records().unwrap();
        assert_eq!(recs.len(), 3);
    }

    #[test]
    fn test_first_end_of_line() {
        let mut p = parse("a\nb");
        p.next_record().unwrap();
        assert_eq!(p.first_end_of_line(), Some("\n"));
    }

    #[test]
    fn test_current_line_number() {
        let mut p = parse("a\nb\nc");
        p.next_record().unwrap();
        p.next_record().unwrap();
        assert!(p.current_line_number() >= 1);
    }

    #[test]
    fn test_character_position() {
        let mut p = parse("abc,def\ngh");
        let r1 = p.next_record().unwrap().unwrap();
        assert_eq!(r1.character_position(), 0);
        let r2 = p.next_record().unwrap().unwrap();
        assert!(r2.character_position() > 0);
    }

    #[test]
    fn test_ignore_header_case() {
        let fmt = CSVFormat::default()
            .with_header(vec![])
            .with_ignore_header_case(true);
        let mut p = parse_str("Name,Age\nAlice,30", fmt).unwrap();
        // header_map keys must be original-case
        let hm = p.header_map().unwrap();
        assert!(hm.contains_key("Name"), "expected original-case key 'Name', got {:?}", hm);
        assert!(hm.contains_key("Age"), "expected original-case key 'Age', got {:?}", hm);
        assert!(!hm.contains_key("name"), "should not have lowercase key 'name'");
        // record lookups must be case-insensitive and to_map must yield original-case keys
        let rec = p.next_record().unwrap().unwrap();
        assert_eq!(rec.get_by_name("name"), Some("Alice"));
        assert_eq!(rec.get_by_name("NAME"), Some("Alice"));
        assert_eq!(rec.get_by_name("Name"), Some("Alice"));
        assert!(rec.is_mapped("name"));
        assert!(rec.is_mapped("NAME"));
        assert!(rec.is_set("age"));
        let rm = rec.to_map();
        assert!(rm.contains_key("Name"), "to_map must use original-case keys, got {:?}", rm);
        assert!(rm.contains_key("Age"), "to_map must use original-case keys, got {:?}", rm);
    }
}
