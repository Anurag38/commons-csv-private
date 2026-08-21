use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use crate::constants;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::{CsvError, CsvResult};
use crate::format::CsvFormat;
use crate::lexer::Lexer;
use crate::quote_mode::QuoteMode;
use crate::reader::ExtendedBufferedReader;
use crate::record::CsvRecord;
use crate::token::{Token, TokenType};

/// Internal header info (ported from the nested `Headers` class in CSVParser.java).
struct Headers {
    /// name → 0-based column index. Keys are lowercased when ignore_header_case.
    /// Wrapped in Arc so CsvRecord can share it without cloning.
    header_map: Option<Arc<HashMap<String, usize>>>,
    /// header names in column order (original casing).
    header_names: Vec<String>,
}

/// CSV parser that reads records from a stream.
/// Ported from CSVParser.java.
pub struct CsvParser<R: Read> {
    pub(crate) format: CsvFormat,
    lexer: Lexer<R>,
    headers: Headers,
    pub(crate) record_number: i64,
    character_offset: i64,
    pub(crate) header_comment: Option<String>,
    pub(crate) trailer_comment: Option<String>,
    closed: bool,
    /// Record accumulation buffer, reused across calls.
    record_list: Vec<Option<String>>,
}

impl<R: Read> CsvParser<R> {
    /// Create a new parser with the given reader and format.
    /// Equivalent to Java `new CSVParser(reader, format, 0, 1)`.
    pub fn new(reader: R, format: CsvFormat) -> CsvResult<Self> {
        Self::new_with_offsets(reader, format, 0, 1)
    }

    /// Create a parser with explicit character offset and starting record number.
    pub fn new_with_offsets(
        reader: R,
        format: CsvFormat,
        character_offset: i64,
        record_number_start: i64,
    ) -> CsvResult<Self> {
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(ebr, format.clone());
        let mut parser = CsvParser {
            format,
            lexer,
            headers: Headers {
                header_map: None,
                header_names: Vec::new(),
            },
            record_number: record_number_start - 1,
            character_offset,
            header_comment: None,
            trailer_comment: None,
            closed: false,
            record_list: Vec::new(),
        };
        parser.headers = parser.create_headers()?;
        Ok(parser)
    }

    // -----------------------------------------------------------------------
    // Factory methods
    // -----------------------------------------------------------------------

    /// Parse from a string slice.
    pub fn parse_str(
        input: &str,
        format: CsvFormat,
    ) -> CsvResult<CsvParser<std::io::Cursor<Vec<u8>>>> {
        let cursor = std::io::Cursor::new(input.as_bytes().to_vec());
        CsvParser::new(cursor, format)
    }

    /// Parse from a file path.
    pub fn parse_path(
        path: &Path,
        format: CsvFormat,
    ) -> CsvResult<CsvParser<std::io::BufReader<std::fs::File>>> {
        let file = std::fs::File::open(path)?;
        let reader = std::io::BufReader::new(file);
        CsvParser::new(reader, format)
    }

    // -----------------------------------------------------------------------
    // Header creation (ported from createHeaders())
    // -----------------------------------------------------------------------

    fn create_headers(&mut self) -> CsvResult<Headers> {
        // If the format has no header defined (None), skip header processing.
        let format_header: Vec<String> = match self.format.header() {
            None => {
                return Ok(Headers {
                    header_map: None,
                    header_names: Vec::new(),
                });
            }
            Some(h) => h.to_vec(),
        };

        // headerMap is always created when formatHeader != null
        let mut header_map: HashMap<String, usize> = HashMap::new();
        let mut header_names: Vec<String> = Vec::new();

        // Determine the actual record to use as headers
        let header_record: Option<Vec<Option<String>>> = if format_header.is_empty() {
            // Read header from first line of the file
            let next_record = self.next_record_internal()?;
            if let Some(rec) = next_record {
                self.header_comment = rec.comment.clone();
                Some(rec.values.clone())
            } else {
                None
            }
        } else {
            if self.format.skip_header_record() {
                let next_record = self.next_record_internal()?;
                if let Some(rec) = next_record {
                    self.header_comment = rec.comment.clone();
                }
            }
            // Wrap explicit strings as Some(String)
            Some(format_header.iter().map(|s| Some(s.clone())).collect())
        };

        // Build the name-to-index mappings
        if let Some(hr) = header_record {
            header_names.reserve(hr.len());
            let mut observed_missing = false;

            for (i, header_opt) in hr.iter().enumerate() {
                let header_str: &str = header_opt.as_deref().unwrap_or("");
                let blank_header = is_blank(header_str);

                if blank_header && !self.format.allow_missing_column_names() {
                    return Err(CsvError::IllegalArgument(format!(
                        "A header name is missing in {:?}",
                        hr.iter()
                            .map(|h| h.as_deref().unwrap_or(""))
                            .collect::<Vec<_>>()
                    )));
                }

                // For case-insensitive lookup, use lowercase key; otherwise original.
                let map_key = if self.format.ignore_header_case() {
                    header_str.to_lowercase()
                } else {
                    header_str.to_string()
                };

                // Check for duplicates
                let contains_header = if blank_header {
                    observed_missing
                } else {
                    header_map.contains_key(&map_key)
                };

                let header_mode = self.format.duplicate_header_mode();
                let duplicates_allowed = header_mode == Some(DuplicateHeaderMode::ALLOW_ALL);
                let empty_duplicates_allowed = header_mode == Some(DuplicateHeaderMode::ALLOW_EMPTY);

                if contains_header
                    && !duplicates_allowed
                    && !(blank_header && empty_duplicates_allowed)
                {
                    return Err(CsvError::IllegalArgument(format!(
                        "The header contains a duplicate name: \"{}\" in {:?}. \
                        If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                        header_str,
                        hr.iter()
                            .map(|h| h.as_deref().unwrap_or(""))
                            .collect::<Vec<_>>()
                    )));
                }

                observed_missing |= blank_header;

                // Java: `if (header != null)` — only skip truly null Options
                if header_opt.is_some() {
                    header_map.insert(map_key, i);
                    header_names.push(header_str.to_string());
                }
            }
        }

        Ok(Headers {
            header_map: Some(Arc::new(header_map)),
            header_names,
        })
    }

    // -----------------------------------------------------------------------
    // Record parsing (ported from nextRecord())
    // -----------------------------------------------------------------------

    /// Internal: read the next record, called by both create_headers and the public API.
    fn next_record_internal(&mut self) -> CsvResult<Option<CsvRecord>> {
        self.record_list.clear();
        let mut comment_buf: Option<String> = None;
        let start_char_position = self.lexer.character_position() + self.character_offset;
        let mut token = Token::new();

        loop {
            token.reset();
            self.lexer.next_token(&mut token)?;

            match token.token_type {
                TokenType::TOKEN => {
                    self.add_record_value(&token, false);
                    // Keep looping (token_type == TOKEN → continue)
                }
                TokenType::EORECORD => {
                    self.add_record_value(&token, true);
                    // Break
                }
                TokenType::EOF => {
                    if token.is_ready {
                        self.add_record_value(&token, true);
                    } else if comment_buf.is_some() {
                        self.trailer_comment = std::mem::take(&mut comment_buf);
                    }
                    // Break
                }
                TokenType::INVALID => {
                    return Err(CsvError::Csv(format!(
                        "(line {}) invalid parse sequence",
                        self.lexer.current_line_number()
                    )));
                }
                TokenType::COMMENT => {
                    match comment_buf {
                        None => {
                            comment_buf = Some(std::mem::take(&mut token.content));
                        }
                        Some(ref mut sb) => {
                            sb.push(constants::LF as u8 as char);
                            sb.push_str(&token.content);
                        }
                    }
                    // Treat as TOKEN to continue the loop
                    token.token_type = TokenType::TOKEN;
                }
            }

            if token.token_type != TokenType::TOKEN {
                break;
            }
        }

        if !self.record_list.is_empty() {
            self.record_number += 1;
            let comment = comment_buf;
            let hmap = self.headers.header_map.clone();
            let record = CsvRecord::new(
                self.record_list.drain(..).collect(),
                hmap,
                comment,
                self.record_number,
                start_char_position,
            );
            Ok(Some(record))
        } else {
            Ok(None)
        }
    }

    /// Trim and add a value to the current record (ported from addRecordValue).
    fn add_record_value(&mut self, token: &Token, last_record: bool) {
        let input = self.format.trim_value(&token.content);
        // Drop the empty artifact produced by a trailing delimiter (unquoted only).
        if last_record
            && input.is_empty()
            && self.format.trailing_delimiter()
            && !token.is_quoted
        {
            return;
        }
        let value = self.handle_null(input, token.is_quoted);
        self.record_list.push(value);
    }

    /// Handle null-string semantics (ported from handleNull).
    fn handle_null(&self, input: &str, is_quoted: bool) -> Option<String> {
        let null_string = self.format.null_string();
        let strict_quote_mode = self.is_strict_quote_mode();

        if let Some(ns) = null_string {
            if input == ns {
                // In strict quote mode a quoted null-string keeps its value.
                if strict_quote_mode && is_quoted {
                    return Some(input.to_string());
                }
                return None;
            }
        }

        // No nullString: in strict quote mode, unquoted empty → null.
        if strict_quote_mode && null_string.is_none() && input.is_empty() && !is_quoted {
            return None;
        }

        Some(input.to_string())
    }

    fn is_strict_quote_mode(&self) -> bool {
        matches!(
            self.format.quote_mode(),
            Some(QuoteMode::ALL_NON_NULL) | Some(QuoteMode::NON_NUMERIC)
        )
    }

    // -----------------------------------------------------------------------
    // Public API
    // -----------------------------------------------------------------------

    /// Parse all remaining records into a Vec, respecting max_rows via iter().
    pub fn records(&mut self) -> CsvResult<Vec<CsvRecord>> {
        self.iter().collect()
    }

    /// Return an iterator over records, respecting max_rows.
    pub fn iter(&mut self) -> impl Iterator<Item = CsvResult<CsvRecord>> + '_ {
        let mut record_count: i64 = 0;
        std::iter::from_fn(move || {
            if self.closed {
                return None;
            }
            if !self.format.use_row(record_count + 1) {
                return None;
            }
            match self.next_record_internal() {
                Ok(Some(rec)) => {
                    record_count += 1;
                    Some(Ok(rec))
                }
                Ok(None) => None,
                Err(e) => Some(Err(e)),
            }
        })
    }

    /// Read the next record, or None at end-of-input.
    pub fn next_record(&mut self) -> CsvResult<Option<CsvRecord>> {
        if self.closed {
            return Ok(None);
        }
        self.next_record_internal()
    }

    /// Returns the current record number (0 before any records read).
    pub fn record_number(&self) -> i64 {
        self.record_number
    }

    /// Returns the current line number.
    pub fn current_line_number(&self) -> i64 {
        self.lexer.current_line_number()
    }

    /// Returns the first end-of-line string encountered (delegated to lexer).
    pub fn get_first_end_of_line(&self) -> &str {
        self.lexer.first_eol().unwrap_or("")
    }

    /// Returns the header map (name → column index), if headers are defined.
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.headers.header_map.as_deref()
    }

    /// Returns the header names in order, if headers are defined.
    pub fn header_names(&self) -> Option<&[String]> {
        if self.headers.header_map.is_some() {
            Some(self.headers.header_names.as_slice())
        } else {
            None
        }
    }

    /// Returns the header comment, if any.
    pub fn header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Returns the trailer comment, if any.
    pub fn trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Returns true if a header comment was seen.
    pub fn has_header_comment(&self) -> bool {
        self.header_comment.is_some()
    }

    /// Returns true if a trailer comment was seen.
    pub fn has_trailer_comment(&self) -> bool {
        self.trailer_comment.is_some()
    }

    /// Returns true if the parser has been closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Close the parser and release resources.
    pub fn close(&mut self) -> CsvResult<()> {
        self.closed = true;
        Ok(())
    }
}

// -----------------------------------------------------------------------
// Helper
// -----------------------------------------------------------------------

/// Returns true if the string is null, empty, or all ASCII chars <= U+0020.
fn is_blank(s: &str) -> bool {
    s.bytes().all(|b| b <= b' ')
}

// -----------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::predefined;

    fn default_format() -> CsvFormat {
        predefined::csv_format_default()
    }

    fn parse(input: &str, format: CsvFormat) -> CsvResult<CsvParser<std::io::Cursor<Vec<u8>>>> {
        CsvParser::<std::io::Cursor<Vec<u8>>>::parse_str(input, format)
    }

    // --- records ---

    #[test]
    fn test_empty_input() -> CsvResult<()> {
        let mut parser = parse("", default_format())?;
        let records = parser.records()?;
        assert!(records.is_empty());
        Ok(())
    }

    #[test]
    fn test_single_record() -> CsvResult<()> {
        let mut parser = parse("a,b,c", default_format())?;
        let records = parser.records()?;
        assert_eq!(records.len(), 1);
        assert_eq!(
            records[0].values(),
            &[
                Some("a".into()),
                Some("b".into()),
                Some("c".into())
            ]
        );
        Ok(())
    }

    #[test]
    fn test_multiple_records() -> CsvResult<()> {
        let mut parser = parse("a,b\nc,d", default_format())?;
        let records = parser.records()?;
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].values()[0], Some("a".into()));
        assert_eq!(records[1].values()[0], Some("c".into()));
        Ok(())
    }

    #[test]
    fn test_record_numbers() -> CsvResult<()> {
        let mut parser = parse("a\nb\nc", default_format())?;
        let records = parser.records()?;
        assert_eq!(records[0].record_number, 1);
        assert_eq!(records[1].record_number, 2);
        assert_eq!(records[2].record_number, 3);
        Ok(())
    }

    // --- headers ---

    #[test]
    fn test_auto_header_from_first_row() -> CsvResult<()> {
        // Empty header vec → read header from first row
        let fmt = default_format()
            .builder()
            .set_header_vec(vec![])
            .build()?;
        let mut parser = parse("name,age\nAlice,30\nBob,25", fmt)?;
        let records = parser.records()?;
        assert_eq!(records.len(), 2);
        assert_eq!(
            parser.header_names(),
            Some(&["name".to_string(), "age".to_string()][..])
        );
        Ok(())
    }

    #[test]
    fn test_explicit_header() -> CsvResult<()> {
        let fmt = default_format()
            .builder()
            .set_header_vec(vec!["col1".to_string(), "col2".to_string()])
            .build()?;
        let mut parser = parse("a,b\nc,d", fmt)?;
        let records = parser.records()?;
        assert_eq!(records.len(), 2);
        assert_eq!(
            parser.header_names(),
            Some(&["col1".to_string(), "col2".to_string()][..])
        );
        Ok(())
    }

    #[test]
    fn test_skip_header_record() -> CsvResult<()> {
        let fmt = default_format()
            .builder()
            .set_header_vec(vec!["col1".to_string(), "col2".to_string()])
            .set_skip_header_record(true)
            .build()?;
        let mut parser = parse("name,age\nAlice,30", fmt)?;
        let records = parser.records()?;
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].values()[0], Some("Alice".into()));
        Ok(())
    }

    #[test]
    fn test_header_duplicate_disallow() {
        // The format builder validates duplicate headers under DISALLOW mode at build time
        // (matching Java's IllegalArgumentException path), so build() returns Err.
        let result = default_format()
            .builder()
            .set_header_vec(vec!["col".to_string(), "col".to_string()])
            .set_duplicate_header_mode(DuplicateHeaderMode::DISALLOW)
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn test_header_duplicate_allow_all() -> CsvResult<()> {
        let fmt = default_format()
            .builder()
            .set_header_vec(vec!["col".to_string(), "col".to_string()])
            .set_duplicate_header_mode(DuplicateHeaderMode::ALLOW_ALL)
            .build()?;
        let mut parser = parse("a,b", fmt)?;
        let records = parser.records()?;
        assert_eq!(records.len(), 1);
        Ok(())
    }

    #[test]
    fn test_ignore_header_case() -> CsvResult<()> {
        let fmt = default_format()
            .builder()
            .set_header_vec(vec!["Name".to_string(), "Age".to_string()])
            .set_ignore_header_case(true)
            .build()?;
        let mut parser = parse("Alice,30", fmt)?;
        // With ignore_header_case, keys are stored lowercase.
        let hmap = parser.header_map().unwrap();
        assert!(hmap.contains_key("name"), "expected 'name' key");
        assert!(hmap.contains_key("age"), "expected 'age' key");
        Ok(())
    }

    // --- nulls ---

    #[test]
    fn test_null_string() -> CsvResult<()> {
        let fmt = default_format()
            .builder()
            .set_null_string(Some("NULL"))
            .build()?;
        let mut parser = parse("a,NULL,b", fmt)?;
        let records = parser.records()?;
        assert_eq!(records[0].values()[1], None);
        assert_eq!(records[0].values()[0], Some("a".into()));
        Ok(())
    }

    #[test]
    fn test_empty_not_null_without_null_string() -> CsvResult<()> {
        let mut parser = parse("a,,b", default_format())?;
        let records = parser.records()?;
        // Without nullString, empty field stays as Some("")
        assert_eq!(records[0].values()[1], Some("".into()));
        Ok(())
    }

    #[test]
    fn test_strict_quote_mode_unquoted_empty_is_null() -> CsvResult<()> {
        let fmt = default_format()
            .builder()
            .set_quote_mode(Some(QuoteMode::ALL_NON_NULL))
            .build()?;
        let mut parser = parse("a,,b", fmt)?;
        let records = parser.records()?;
        // In ALL_NON_NULL, unquoted empty → null
        assert_eq!(records[0].values()[1], None);
        Ok(())
    }

    #[test]
    fn test_trailing_delimiter() -> CsvResult<()> {
        let fmt = default_format()
            .builder()
            .set_trailing_delimiter(true)
            .build()?;
        let mut parser = parse("a,b,", fmt)?;
        let records = parser.records()?;
        // Trailing comma: empty field should be dropped
        assert_eq!(records[0].values().len(), 2);
        Ok(())
    }

    #[test]
    fn test_comment() -> CsvResult<()> {
        let fmt = default_format()
            .builder()
            .set_comment_marker(Some('#'))
            .build()?;
        let mut parser = parse("# comment\na,b", fmt)?;
        let records = parser.records()?;
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].comment, Some("comment".to_string()));
        Ok(())
    }

    #[test]
    fn test_is_closed() -> CsvResult<()> {
        let mut parser = parse("a,b", default_format())?;
        assert!(!parser.is_closed());
        parser.close()?;
        assert!(parser.is_closed());
        Ok(())
    }

    #[test]
    fn test_max_rows() -> CsvResult<()> {
        let fmt = default_format().builder().set_max_rows(2).build()?;
        let mut parser = parse("a\nb\nc\nd", fmt)?;
        let mut count = 0;
        for rec in parser.iter() {
            rec?;
            count += 1;
        }
        assert_eq!(count, 2);
        Ok(())
    }

    #[test]
    fn test_trim_false_preserves_spaces() -> CsvResult<()> {
        // Golden case 9: trim NOT enabled — spaces must be returned unchanged.
        let fmt = default_format().builder().set_trim(false).build()?;
        let mut parser = parse(" , \t ,  ", fmt)?;
        let records = parser.records()?;
        assert_eq!(records.len(), 1);
        let row = &records[0];
        assert_eq!(row.get(0), Some(" "));
        assert_eq!(row.get(1), Some(" \t "));
        assert_eq!(row.get(2), Some("  "));
        Ok(())
    }

    #[test]
    fn test_trim_true_strips_spaces() -> CsvResult<()> {
        let fmt = default_format().builder().set_trim(true).build()?;
        let mut parser = parse(" hello , world ", fmt)?;
        let records = parser.records()?;
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].get(0), Some("hello"));
        assert_eq!(records[0].get(1), Some("world"));
        Ok(())
    }

    #[test]
    fn test_missing_column_names_allowed() -> CsvResult<()> {
        let fmt = default_format()
            .builder()
            .set_header_vec(vec![
                "col1".to_string(),
                "".to_string(),
                "col3".to_string(),
            ])
            .set_allow_missing_column_names(true)
            .set_duplicate_header_mode(DuplicateHeaderMode::ALLOW_EMPTY)
            .build()?;
        let mut parser = parse("a,b,c", fmt)?;
        let records = parser.records()?;
        assert_eq!(records.len(), 1);
        Ok(())
    }
}
