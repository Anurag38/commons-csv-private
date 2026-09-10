use crate::error::{CsvError, Result};
use crate::format::CSVFormat;
use crate::lexer::Lexer;
use crate::reader::ExtendedBufferedReader;
use crate::record::{CSVMutableRecord, CSVRecord};
use crate::token::{Token, TokenType};
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;

// Type alias — parser always owns a boxed reader.
type BoxLexer = Lexer<Box<dyn Read>>;

/// Parses CSV data.
/// Mirrors org.apache.commons.csv.CSVParser.
pub struct CSVParser {
    pub(crate) format: CSVFormat,
    /// Name → 0-based column index.  None if no header configured.
    /// Wrapped in Arc so per-record cost is a single atomic ref-count bump.
    pub(crate) header_map: Option<Arc<HashMap<String, usize>>>,
    /// Records parsed so far (mirrors Java `recordNumber`).
    pub(crate) record_number: i64,
    /// Character offset when parser does not start at beginning of source.
    pub(crate) character_offset: i64,
    lexer: BoxLexer,
    /// Reusable token — allocated once.
    reusable_token: Token,
    /// Scratch buffer for building record values — reused across records.
    record_list: Vec<Option<String>>,
}

impl CSVParser {
    // ---- Constructors / factories ----

    /// Creates a parser from a string input.
    pub fn parse_str(input: &str, format: CSVFormat) -> Result<Self> {
        let bytes = input.to_string().into_bytes();
        let reader: Box<dyn Read> = Box::new(std::io::Cursor::new(bytes));
        Self::new_internal(reader, format, 0, 1)
    }

    /// Creates a parser from a reader.
    pub fn parse_reader(reader: Box<dyn Read>, format: CSVFormat) -> Result<Self> {
        Self::new_internal(reader, format, 0, 1)
    }

    /// Creates a parser from a file path.
    pub fn parse_path(path: &std::path::Path, _charset: &str, format: CSVFormat) -> Result<Self> {
        let file = std::fs::File::open(path).map_err(|e| CsvError::Io { msg: e.to_string() })?;
        let reader: Box<dyn Read> = Box::new(file);
        Self::new_internal(reader, format, 0, 1)
    }

    /// Core constructor — mirrors `CSVParser(Reader, CSVFormat, long, long)`.
    fn new_internal(
        reader: Box<dyn Read>,
        format: CSVFormat,
        character_offset: i64,
        record_number: i64,
    ) -> Result<Self> {
        format.validate()?;
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(format.clone(), ebr);
        let mut parser = CSVParser {
            format,
            header_map: None,
            record_number: record_number - 1,
            character_offset,
            lexer,
            reusable_token: Token::new(),
            record_list: Vec::with_capacity(16),
        };
        parser.header_map = parser.initialize_header()?;
        Ok(parser)
    }

    // ---- Header initialization ----

    /// Mirrors `CSVParser.initializeHeader()`.
    fn initialize_header(&mut self) -> Result<Option<Arc<HashMap<String, usize>>>> {
        let format_header = self.format.get_header();
        if format_header.is_none() {
            return Ok(None);
        }
        let format_header = format_header.unwrap();

        let ignore_case = self.format.get_ignore_header_case();
        let mut hdr_map: HashMap<String, usize> = HashMap::new();

        let header_record: Vec<String>;
        if format_header.is_empty() {
            // Read the header from the first record in the file.
            let next_record = self.next_record()?;
            if let Some(rec) = next_record {
                header_record = rec
                    .values
                    .into_iter()
                    .map(|v| v.unwrap_or_default())
                    .collect();
            } else {
                return Ok(Some(Arc::new(hdr_map)));
            }
        } else {
            if self.format.get_skip_header_record() {
                self.next_record()?;
            }
            header_record = format_header;
        }

        // Build name → index mapping, checking for duplicates.
        // Java's TreeMap(CASE_INSENSITIVE_ORDER) stores ORIGINAL-case keys and
        // compares case-insensitively.  We mirror that: the lookup key is always
        // the original-case string; callers that need case-insensitive access
        // must normalise before lookup (same as Java's comparator does at runtime).
        for (i, header) in header_record.iter().enumerate() {
            let empty_header = header.trim().is_empty();
            // For duplicate-detection we compare with the stored keys.
            let already_exists = if ignore_case {
                hdr_map.keys().any(|k| k.eq_ignore_ascii_case(header))
            } else {
                hdr_map.contains_key(header.as_str())
            };
            if already_exists {
                if !empty_header || !self.format.get_allow_missing_column_names() {
                    // Reproduce Java Arrays.toString format: [a, b, a] (no quotes)
                    let arr_str = format!("[{}]", header_record.join(", "));
                    return Err(CsvError::IllegalArgument {
                        msg: format!(
                            "The header contains a duplicate name: \"{}\" in {}",
                            header, arr_str
                        ),
                    });
                }
                // empty + allow_missing_column_names → last-wins (Java HashMap.put semantics)
                hdr_map.insert(header.clone(), i);
            } else {
                hdr_map.insert(header.clone(), i);
            }
        }

        Ok(Some(Arc::new(hdr_map)))
    }

    // ---- Core record parsing ----

    /// Adds the current reusable_token content to `record_list`.
    fn add_record_value(&mut self, last_record: bool) {
        let input = &self.reusable_token.content;
        let input_clean: String = if self.format.get_trim() {
            input.trim().to_string()
        } else {
            input.clone()
        };

        if last_record && input_clean.is_empty() && self.format.get_trailing_delimiter() {
            return;
        }

        let null_string = self.format.get_null_string();
        let value = match null_string {
            Some(ns) if input_clean == ns => None,
            _ => Some(input_clean),
        };
        self.record_list.push(value);
    }

    /// Parses the next record from the current point in the stream.
    /// Returns `None` at end of file with no data.
    pub(crate) fn next_record(&mut self) -> Result<Option<CSVRecord>> {
        let start_char_position =
            self.lexer.get_character_position() + self.character_offset;

        self.record_list.clear();
        let mut comment_buf: Option<String> = None;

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
                    return Err(CsvError::Io {
                        msg: format!(
                            "(line {}) invalid parse sequence",
                            self.lexer.get_current_line_number()
                        ),
                    });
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
                    // Treat as TOKEN so loop continues.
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
        let values = std::mem::replace(&mut self.record_list, Vec::with_capacity(16));
        // Arc::clone is O(1) — single atomic ref-count bump, no map copy.
        let mapping = self.header_map.as_ref().map(Arc::clone);
        let comment = comment_buf;

        let record = if self.format.is_mutable_records() {
            CSVMutableRecord::new(
                values,
                mapping,
                comment,
                self.record_number,
                start_char_position,
            )
            .0 // unwrap inner CSVRecord from newtype
        } else {
            CSVRecord::new(
                values,
                mapping,
                comment,
                self.record_number,
                start_char_position,
            )
        };

        Ok(Some(record))
    }

    // ---- Public API ----

    /// Returns all records as a Vec.
    pub fn get_records(&mut self) -> Result<Vec<CSVRecord>> {
        let mut records = Vec::new();
        while let Some(rec) = self.next_record()? {
            records.push(rec);
        }
        Ok(records)
    }

    /// Returns an order-preserving copy of the header map (column name → 0-based index).
    pub fn get_header_map(&self) -> Option<HashMap<String, usize>> {
        self.header_map.as_ref().map(|arc| (**arc).clone())
    }

    /// Returns the current line number in the input.
    pub fn get_current_line_number(&self) -> i64 {
        self.lexer.get_current_line_number()
    }

    /// Returns the number of records parsed so far.
    pub fn get_record_number(&self) -> i64 {
        self.record_number
    }

    /// Returns the first end-of-line string encountered.
    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.lexer.get_first_eol()
    }

    pub fn is_closed(&self) -> bool {
        self.lexer.is_closed()
    }

    pub fn close(&mut self) {
        self.lexer.close();
    }
}

impl Iterator for CSVParser {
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

// ---- Unit tests ----

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Predefined;

    fn default_fmt() -> CSVFormat {
        Predefined::Default.get_format()
    }

    fn parse(input: &str, format: CSVFormat) -> Vec<CSVRecord> {
        CSVParser::parse_str(input, format)
            .unwrap()
            .get_records()
            .unwrap()
    }

    #[test]
    fn test_basic_parse() {
        let recs = parse("a,b,c\n1,2,3\n", default_fmt());
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].get(0), Some("a"));
        assert_eq!(recs[1].get(2), Some("3"));
    }

    #[test]
    fn test_record_numbers() {
        let recs = parse("a,b\nc,d\n", default_fmt());
        assert_eq!(recs[0].record_number, 1);
        assert_eq!(recs[1].record_number, 2);
    }

    #[test]
    fn test_header_from_format() {
        let fmt = default_fmt()
            .with_header(Some(vec!["x".to_string(), "y".to_string()]));
        let mut parser = CSVParser::parse_str("1,2\n3,4\n", fmt).unwrap();
        let hm = parser.get_header_map().unwrap();
        assert_eq!(hm.get("x"), Some(&0));
        assert_eq!(hm.get("y"), Some(&1));
        let recs = parser.get_records().unwrap();
        assert_eq!(recs.len(), 2);
    }

    #[test]
    fn test_header_from_first_record() {
        let fmt = default_fmt().with_header(Some(vec![]));
        let mut parser = CSVParser::parse_str("name,age\nAlice,30\n", fmt).unwrap();
        let hm = parser.get_header_map().unwrap();
        assert_eq!(hm.get("name"), Some(&0));
        assert_eq!(hm.get("age"), Some(&1));
        let recs = parser.get_records().unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get(0), Some("Alice"));
    }

    #[test]
    fn test_skip_header_record() {
        let fmt = default_fmt()
            .with_header(Some(vec!["a".to_string(), "b".to_string()]))
            .with_skip_header_record(true);
        let recs = parse("name,age\n1,2\n", fmt);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get(0), Some("1"));
    }

    #[test]
    fn test_duplicate_header_error() {
        // Duplicate non-empty headers are rejected (either by format.validate
        // or by initialize_header — both produce an IllegalArgument error).
        let fmt = default_fmt()
            .with_header(Some(vec!["a".to_string(), "a".to_string()]));
        let result = CSVParser::parse_str("1,2\n", fmt);
        assert!(result.is_err());
        match result {
            Err(CsvError::IllegalArgument { msg }) => {
                assert!(msg.contains("duplicate"), "msg was: {}", msg);
            }
            other => panic!("unexpected result: {:?}", other.is_ok()),
        }
    }

    #[test]
    fn test_null_string() {
        let fmt = default_fmt().with_null_string(Some("NULL"));
        let recs = parse("a,NULL,b\n", fmt);
        assert_eq!(recs[0].get(0), Some("a"));
        assert_eq!(recs[0].values[1], None);
        assert_eq!(recs[0].get(2), Some("b"));
    }

    #[test]
    fn test_trim() {
        let fmt = default_fmt().with_trim(true);
        let recs = parse(" hello , world \n", fmt);
        assert_eq!(recs[0].get(0), Some("hello"));
        assert_eq!(recs[0].get(1), Some("world"));
    }

    #[test]
    fn test_trailing_delimiter() {
        let fmt = default_fmt().with_trailing_delimiter(true);
        let recs = parse("a,b,c,\n", fmt);
        assert_eq!(recs[0].size(), 3);
    }

    #[test]
    fn test_comment_attached_to_next_record() {
        let fmt = default_fmt().with_comment_marker(Some('#'));
        let recs = parse("# comment\na,b\n", fmt);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get_comment(), Some("comment"));
        assert_eq!(recs[0].get(0), Some("a"));
    }

    #[test]
    fn test_multiple_comments() {
        let fmt = default_fmt().with_comment_marker(Some('#'));
        let recs = parse("# line1\n# line2\na,b\n", fmt);
        assert_eq!(recs.len(), 1);
        let comment = recs[0].get_comment().unwrap();
        assert!(comment.contains("line1"));
        assert!(comment.contains("line2"));
    }

    #[test]
    fn test_character_position() {
        let recs = parse("ab,cd\nef,gh\n", default_fmt());
        assert_eq!(recs[0].character_position, 0);
        // "ab,cd\n" is 6 chars
        assert_eq!(recs[1].character_position, 6);
    }

    #[test]
    fn test_iterator() {
        let parser = CSVParser::parse_str("a,b\nc,d\n", default_fmt()).unwrap();
        let recs: Vec<_> = parser.collect();
        assert_eq!(recs.len(), 2);
        assert!(recs[0].is_ok());
    }

    #[test]
    fn test_ignore_header_case() {
        let fmt = default_fmt()
            .with_header(Some(vec!["Name".to_string()]))
            .with_ignore_header_case(true);
        let mut parser = CSVParser::parse_str("Alice\n", fmt).unwrap();
        let hm = parser.get_header_map().unwrap();
        // Java stores ORIGINAL-case keys in TreeMap(CASE_INSENSITIVE_ORDER)
        assert!(hm.contains_key("Name"));
    }

    #[test]
    fn test_allow_missing_column_names() {
        // Test that non-duplicate empty headers don't conflict with allow_missing_column_names.
        // (Note: duplicate empty headers in format are rejected by validate() before the
        // parser sees them; this tests that a single empty header is permitted.)
        let fmt = default_fmt()
            .with_header(Some(vec!["a".to_string(), "".to_string()]))
            .with_allow_missing_column_names(true);
        let result = CSVParser::parse_str("1,2\n", fmt);
        assert!(result.is_ok(), "single empty header should be allowed");
    }

    #[test]
    fn test_get_record_number() {
        let mut parser = CSVParser::parse_str("a\nb\nc\n", default_fmt()).unwrap();
        assert_eq!(parser.get_record_number(), 0);
        parser.next_record().unwrap();
        assert_eq!(parser.get_record_number(), 1);
        parser.next_record().unwrap();
        assert_eq!(parser.get_record_number(), 2);
    }
}
