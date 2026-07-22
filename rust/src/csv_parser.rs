use std::collections::HashMap;
use std::io::Read;

use crate::csv_format::CsvFormat;
use crate::csv_mutable_record::CSVMutableRecord;
use crate::csv_record::CSVRecord;
use crate::error::CsvError;
use crate::extended_buffered_reader::ExtendedBufferedReader;
use crate::lexer::Lexer;
use crate::token::{Token, Type};

/// Port of Java's `CSVParser`. Parses CSV input record-by-record.
///
/// Holds a `Lexer`, a header mapping (column name → 0-based index), and
/// counters for the current line and record number.
pub struct CsvParser<R: Read> {
    format: CsvFormat,
    lexer: Lexer<R>,
    /// column name → column index (None when no header configured)
    header_map: Option<HashMap<String, usize>>,
    /// ordered list of header names (in column order)
    header_names: Option<Vec<String>>,
    record_number: i64,
    character_offset: i64,
    reusable_token: Token,
    record_list: Vec<Option<String>>,
}

impl<R: Read> CsvParser<R> {
    /// Creates a new parser wrapping `reader` with the given `format`.
    ///
    /// If the format specifies a header, the header record is consumed
    /// (and optionally skipped) during construction.
    pub fn new(reader: R, format: CsvFormat) -> Result<Self, CsvError> {
        Self::new_with_offset(reader, format, 0, 1)
    }

    /// Full constructor allowing a character offset and a starting record number.
    pub fn new_with_offset(
        reader: R,
        format: CsvFormat,
        character_offset: i64,
        record_number: i64,
    ) -> Result<Self, CsvError> {
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(&format, ebr);
        let mut parser = CsvParser {
            format,
            lexer,
            header_map: None,
            header_names: None,
            record_number: record_number - 1,
            character_offset,
            reusable_token: Token::new(),
            record_list: Vec::new(),
        };
        let (hmap, hnames) = parser.initialize_header()?;
        parser.header_map = hmap;
        parser.header_names = hnames;
        Ok(parser)
    }

    // ---- Header initialization ----

    fn initialize_header(
        &mut self,
    ) -> Result<(Option<HashMap<String, usize>>, Option<Vec<String>>), CsvError> {
        let format_header = self.format.get_header().map(|s| s.to_vec());
        let format_header = match format_header {
            None => return Ok((None, None)),
            Some(h) => h,
        };

        let ignore_case = self.format.get_ignore_header_case();

        let header_record: Vec<String> = if format_header.is_empty() {
            // read header from the first line of the file
            match self.next_record()? {
                Some(rec) => rec
                    .values()
                    .iter()
                    .map(|v| v.clone().unwrap_or_default())
                    .collect(),
                None => vec![],
            }
        } else {
            if self.format.get_skip_header_record() {
                self.next_record()?;
            }
            format_header
        };

        // Build name → index mapping, applying case folding if requested.
        let mut hmap: HashMap<String, usize> = HashMap::new();
        let allow_missing = self.format.get_allow_missing_column_names();

        for (i, header) in header_record.iter().enumerate() {
            let key = if ignore_case {
                header.to_lowercase()
            } else {
                header.clone()
            };
            let empty = header.trim().is_empty();
            if hmap.contains_key(&key) && (!empty || !allow_missing) {
                return Err(CsvError::IllegalArgument(format!(
                    "The header contains a duplicate name: \"{}\" in {:?}",
                    header, header_record
                )));
            }
            hmap.insert(key, i);
        }

        let names = header_record;
        Ok((Some(hmap), Some(names)))
    }

    // ---- Token → record value ----

    fn add_record_value(&mut self, last_record: bool) {
        let input = self.reusable_token.content.as_str();
        let input_clean: &str = if self.format.get_trim() {
            input.trim()
        } else {
            input
        };
        if last_record && input_clean.is_empty() && self.format.get_trailing_delimiter() {
            return;
        }
        let value = match self.format.get_null_string() {
            Some(null_str) if input_clean == null_str => None,
            _ => Some(input_clean.to_string()),
        };
        self.record_list.push(value);
    }

    // ---- Core parsing ----

    /// Parses the next record from the stream. Returns `None` at EOF.
    pub fn next_record(&mut self) -> Result<Option<CSVRecord>, CsvError> {
        let mut result: Option<CSVRecord> = None;
        self.record_list.clear();
        let mut comment_buf: Option<String> = None;
        let start_char_position =
            self.lexer.get_character_position() as i64 + self.character_offset;

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;

            match self.reusable_token.token_type {
                Type::Token => {
                    self.add_record_value(false);
                }
                Type::Eorecord => {
                    self.add_record_value(true);
                    break;
                }
                Type::Eof => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    }
                    break;
                }
                Type::Invalid => {
                    return Err(CsvError::ParseError(format!(
                        "(line {}) invalid parse sequence",
                        self.get_current_line_number()
                    )));
                }
                Type::Comment => {
                    match comment_buf {
                        None => {
                            comment_buf = Some(self.reusable_token.content.clone());
                        }
                        Some(ref mut buf) => {
                            buf.push('\n');
                            buf.push_str(&self.reusable_token.content);
                        }
                    }
                    // treat as TOKEN so loop continues
                    self.reusable_token.token_type = Type::Token;
                }
            }

            if self.reusable_token.token_type != Type::Token {
                break;
            }
        }

        if !self.record_list.is_empty() {
            self.record_number += 1;
            let comment = comment_buf;
            let values = self.record_list.clone();

            // Build the mapping for this record (caller-supplied mapping or header map).
            let mapping = match &self.header_map {
                Some(hm) => hm.clone(),
                None => HashMap::new(),
            };

            let record = if self.format.get_mutable_records() {
                CSVMutableRecord::new(
                    values,
                    mapping,
                    comment,
                    self.record_number,
                    start_char_position,
                )
                .inner
            } else {
                CSVRecord::new(
                    values,
                    mapping,
                    comment,
                    self.record_number,
                    start_char_position,
                )
            };
            result = Some(record);
        }

        Ok(result)
    }

    /// Reads all remaining records into a `Vec`.
    pub fn get_records(&mut self) -> Result<Vec<CSVRecord>, CsvError> {
        let mut records = Vec::new();
        while let Some(rec) = self.next_record()? {
            records.push(rec);
        }
        Ok(records)
    }

    // ---- Accessors ----

    /// Returns the current line number in the input.
    pub fn get_current_line_number(&self) -> u64 {
        self.lexer.get_current_line_number()
    }

    /// Returns the 1-based record number of the last record returned.
    pub fn get_record_number(&self) -> i64 {
        self.record_number
    }

    /// Returns a clone of the header map (column name → 0-based index), or `None`.
    pub fn get_header_map(&self) -> Option<HashMap<String, usize>> {
        self.header_map.clone()
    }

    /// Returns the ordered list of header names, or `None` if no header was configured.
    pub fn get_header_names(&self) -> Option<&[String]> {
        self.header_names.as_deref()
    }

    /// Returns the first EOL string seen in the input.
    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.lexer.get_first_eol()
    }

    /// Returns `true` if the underlying reader has been closed.
    pub fn is_closed(&self) -> bool {
        self.lexer.is_closed()
    }

    /// Closes the underlying reader.
    pub fn close(&mut self) {
        self.lexer.close();
    }
}

impl<R: Read> Drop for CsvParser<R> {
    fn drop(&mut self) {
        self.close();
    }
}

/// Iterator that yields `Result<CSVRecord, CsvError>`.
pub struct CsvParserIter<R: Read> {
    parser: CsvParser<R>,
}

impl<R: Read> Iterator for CsvParserIter<R> {
    type Item = Result<CSVRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.parser.is_closed() {
            return None;
        }
        match self.parser.next_record() {
            Ok(Some(record)) => Some(Ok(record)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

impl<R: Read> IntoIterator for CsvParser<R> {
    type Item = Result<CSVRecord, CsvError>;
    type IntoIter = CsvParserIter<R>;

    fn into_iter(self) -> Self::IntoIter {
        CsvParserIter { parser: self }
    }
}

// ---- CSVFormat::parse convenience method (cycle-break: lives here, not in csv_format) ----

impl CsvFormat {
    /// Convenience method: parse the given reader with this format.
    ///
    /// Mirrors Java `CSVFormat.parse(Reader)`. Lives here (not in `csv_format`)
    /// so that `csv_format` does not need to import the parser.
    pub fn parse<R: Read>(&self, reader: R) -> Result<CsvParser<R>, CsvError> {
        CsvParser::new(reader, self.clone())
    }
}

// ---- Tests ----

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn parse(input: &str, format: CsvFormat) -> Result<Vec<CSVRecord>, CsvError> {
        let mut p = CsvParser::new(Cursor::new(input.as_bytes().to_vec()), format)?;
        p.get_records()
    }

    fn parse_values(input: &str, format: CsvFormat) -> Vec<Vec<Option<String>>> {
        parse(input, format)
            .unwrap()
            .into_iter()
            .map(|r| r.values().to_vec())
            .collect()
    }

    // ---- RFC4180 basic ----

    #[test]
    fn test_rfc4180_simple() {
        let rows = parse_values("a,b,c\r\n1,2,3", CsvFormat::rfc4180());
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], vec![Some("a".into()), Some("b".into()), Some("c".into())]);
        assert_eq!(rows[1], vec![Some("1".into()), Some("2".into()), Some("3".into())]);
    }

    #[test]
    fn test_rfc4180_quoted_comma() {
        let rows = parse_values("\"a,b\",c", CsvFormat::rfc4180());
        assert_eq!(rows[0], vec![Some("a,b".into()), Some("c".into())]);
    }

    #[test]
    fn test_rfc4180_quoted_newline() {
        let rows = parse_values("\"a\nb\",c", CsvFormat::rfc4180());
        assert_eq!(rows[0], vec![Some("a\nb".into()), Some("c".into())]);
    }

    #[test]
    fn test_rfc4180_doubled_quote() {
        let rows = parse_values("\"a\"\"b\",c", CsvFormat::rfc4180());
        assert_eq!(rows[0], vec![Some("a\"b".into()), Some("c".into())]);
    }

    #[test]
    fn test_rfc4180_empty_fields() {
        let rows = parse_values(",,", CsvFormat::rfc4180());
        assert_eq!(rows[0], vec![Some("".into()), Some("".into()), Some("".into())]);
    }

    #[test]
    fn test_rfc4180_single_field() {
        let rows = parse_values("hello", CsvFormat::rfc4180());
        assert_eq!(rows[0], vec![Some("hello".into())]);
    }

    #[test]
    fn test_rfc4180_empty_input() {
        let rows = parse("", CsvFormat::rfc4180()).unwrap();
        assert!(rows.is_empty());
    }

    // ---- Record numbers ----

    #[test]
    fn test_record_numbers() {
        let recs = parse("a\nb\nc", CsvFormat::default_format()).unwrap();
        assert_eq!(recs[0].get_record_number(), 1);
        assert_eq!(recs[1].get_record_number(), 2);
        assert_eq!(recs[2].get_record_number(), 3);
    }

    // ---- null_string ----

    #[test]
    fn test_null_string() {
        let fmt = CsvFormat::default_format().with_null_string(Some("NULL"));
        let rows = parse_values("a,NULL,c", fmt);
        assert_eq!(rows[0], vec![Some("a".into()), None, Some("c".into())]);
    }

    // ---- trim ----

    #[test]
    fn test_trim() {
        let fmt = CsvFormat::default_format().with_trim(true);
        let rows = parse_values("  a  ,  b  ", fmt);
        assert_eq!(rows[0], vec![Some("a".into()), Some("b".into())]);
    }

    // ---- trailing delimiter ----

    #[test]
    fn test_trailing_delimiter() {
        let fmt = CsvFormat::default_format().with_trailing_delimiter(true);
        let rows = parse_values("a,b,", fmt);
        // trailing empty field should be dropped when trailing_delimiter is set
        assert_eq!(rows[0], vec![Some("a".into()), Some("b".into())]);
    }

    // ---- ignore_empty_lines ----

    #[test]
    fn test_ignore_empty_lines() {
        let fmt = CsvFormat::default_format(); // ignore_empty_lines = true
        let rows = parse_values("\n\na,b\n\nc,d", fmt);
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn test_dont_ignore_empty_lines() {
        let fmt = CsvFormat::rfc4180(); // ignore_empty_lines = false
        let rows = parse_values("\na,b", fmt);
        // empty first line produces a record with one empty field
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], vec![Some("".into())]);
    }

    // ---- Comments ----

    #[test]
    fn test_comment_ignored() {
        let fmt = CsvFormat::default_format().with_comment_marker(Some('#'));
        let rows = parse_values("# comment\na,b", fmt);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0], vec![Some("a".into()), Some("b".into())]);
    }

    #[test]
    fn test_comment_attached_to_record() {
        let fmt = CsvFormat::default_format().with_comment_marker(Some('#'));
        let recs = parse("# comment\na,b", fmt).unwrap();
        assert_eq!(recs[0].get_comment(), Some("comment"));
    }

    // ---- Header from first record ----

    #[test]
    fn test_header_from_first_line() {
        let fmt = CsvFormat::default_format()
            .with_header(Some(vec![])); // empty header → read from first line
        let mut p = CsvParser::new(Cursor::new("name,age\nAlice,30".as_bytes().to_vec()), fmt)
            .unwrap();
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get_by_name("name"), Some("Alice"));
        assert_eq!(recs[0].get_by_name("age"), Some("30"));
    }

    #[test]
    fn test_header_map() {
        let fmt = CsvFormat::default_format().with_header(Some(vec![]));
        let mut p = CsvParser::new(Cursor::new("a,b,c\n1,2,3".as_bytes().to_vec()), fmt).unwrap();
        let hmap = p.get_header_map().unwrap();
        assert_eq!(hmap.get("a"), Some(&0));
        assert_eq!(hmap.get("b"), Some(&1));
        assert_eq!(hmap.get("c"), Some(&2));
        p.get_records().unwrap();
    }

    #[test]
    fn test_header_names() {
        let fmt = CsvFormat::default_format().with_header(Some(vec![]));
        let p = CsvParser::new(Cursor::new("x,y,z\n1,2,3".as_bytes().to_vec()), fmt).unwrap();
        let names = p.get_header_names().unwrap();
        assert_eq!(names, &["x", "y", "z"]);
    }

    // ---- Explicit header (not from file) ----

    #[test]
    fn test_explicit_header() {
        let fmt = CsvFormat::default_format()
            .with_header(Some(vec!["col1".into(), "col2".into()]));
        let mut p = CsvParser::new(Cursor::new("a,b\nc,d".as_bytes().to_vec()), fmt).unwrap();
        let recs = p.get_records().unwrap();
        assert_eq!(recs[0].get_by_name("col1"), Some("a"));
        assert_eq!(recs[1].get_by_name("col2"), Some("d"));
    }

    // ---- skip_header_record ----

    #[test]
    fn test_skip_header_record() {
        let fmt = CsvFormat::default_format()
            .with_header(Some(vec!["a".into(), "b".into()]))
            .with_skip_header_record(true);
        let rows = parse_values("header_a,header_b\n1,2", fmt);
        // The header row is consumed (skipped), so only data row remains
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0], vec![Some("1".into()), Some("2".into())]);
    }

    // ---- ignore_header_case ----

    #[test]
    fn test_ignore_header_case() {
        let fmt = CsvFormat::default_format()
            .with_header(Some(vec![]))
            .with_ignore_header_case(true);
        let mut p = CsvParser::new(
            Cursor::new("Name,Age\nAlice,30".as_bytes().to_vec()),
            fmt,
        )
        .unwrap();
        let recs = p.get_records().unwrap();
        // lookup by lowercase key
        assert_eq!(recs[0].get_by_name("name"), Some("Alice"));
        assert_eq!(recs[0].get_by_name("age"), Some("30"));
    }

    // ---- Duplicate header names ----

    #[test]
    fn test_duplicate_header_error() {
        let fmt = CsvFormat::default_format()
            .with_header(Some(vec![])); // read header from first line
        let result =
            CsvParser::new(Cursor::new("a,b,a\n1,2,3".as_bytes().to_vec()), fmt);
        assert!(result.is_err());
    }

    #[test]
    fn test_duplicate_empty_header_allowed_with_allow_missing() {
        let fmt = CsvFormat::default_format()
            .with_header(Some(vec![]))
            .with_allow_missing_column_names(true);
        // Two empty headers are allowed
        let result = CsvParser::new(Cursor::new(",\n1,2".as_bytes().to_vec()), fmt);
        assert!(result.is_ok());
    }

    // ---- CsvFormat::parse convenience ----

    #[test]
    fn test_csv_format_parse_convenience() {
        let fmt = CsvFormat::default_format();
        let mut p = fmt.parse(Cursor::new("a,b\n1,2".as_bytes().to_vec())).unwrap();
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].get(0), Some("a"));
    }

    // ---- into_iter ----

    #[test]
    fn test_into_iter() {
        let fmt = CsvFormat::default_format();
        let p = CsvParser::new(Cursor::new("a,b\n1,2".as_bytes().to_vec()), fmt).unwrap();
        let recs: Vec<CSVRecord> = p.into_iter().map(|r| r.unwrap()).collect();
        assert_eq!(recs.len(), 2);
    }

    // ---- Escape (Informix) ----

    #[test]
    fn test_informix_escape() {
        let fmt = CsvFormat::informix_unload();
        let rows = parse_values("a\\|b|c", fmt);
        assert_eq!(rows[0], vec![Some("a|b".into()), Some("c".into())]);
    }

    // ---- MySQL null string ----

    #[test]
    fn test_mysql_null_string() {
        let fmt = CsvFormat::mysql();
        let rows = parse_values("a\t\\N\tc", fmt);
        assert_eq!(rows[0][1], None);
    }

    // ---- get_current_line_number ----

    #[test]
    fn test_line_number_advances() {
        let fmt = CsvFormat::default_format();
        let mut p = CsvParser::new(Cursor::new("a\nb\nc".as_bytes().to_vec()), fmt).unwrap();
        p.next_record().unwrap();
        assert!(p.get_current_line_number() >= 1);
    }

    // ---- mutable records ----

    #[test]
    fn test_mutable_records_flag() {
        let fmt = CsvFormat::default_format().with_mutable_records(true);
        let rows = parse_values("a,b", fmt);
        assert_eq!(rows[0], vec![Some("a".into()), Some("b".into())]);
    }

    // ---- close / is_closed ----

    #[test]
    fn test_close() {
        let fmt = CsvFormat::default_format();
        let mut p = CsvParser::new(Cursor::new("a".as_bytes().to_vec()), fmt).unwrap();
        assert!(!p.is_closed());
        p.close();
        assert!(p.is_closed());
    }

    // ---- character_position ----

    #[test]
    fn test_character_position_set() {
        let fmt = CsvFormat::default_format();
        let recs = parse("abc", fmt).unwrap();
        assert_eq!(recs[0].get_character_position(), 0);
    }

    // ---- first_end_of_line ----

    #[test]
    fn test_first_end_of_line_crlf() {
        let fmt = CsvFormat::default_format();
        let mut p = CsvParser::new(Cursor::new("a\r\nb".as_bytes().to_vec()), fmt).unwrap();
        p.next_record().unwrap();
        assert_eq!(p.get_first_end_of_line(), Some("\r\n"));
    }

    // ---- with_first_record_as_header ----

    #[test]
    fn test_with_first_record_as_header() {
        let fmt = CsvFormat::default_format().with_first_record_as_header();
        let mut p = CsvParser::new(Cursor::new("id,val\n1,x".as_bytes().to_vec()), fmt).unwrap();
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get_by_name("id"), Some("1"));
        assert_eq!(recs[0].get_by_name("val"), Some("x"));
    }
}
