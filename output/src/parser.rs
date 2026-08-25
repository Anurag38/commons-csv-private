use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::{CsvError, Result};
use crate::format::CsvFormat;
use crate::lexer::Lexer;
use crate::reader::ExtendedBufferedReader;
use crate::record::CsvRecord;
use crate::token::{Token, TokenType};
use std::collections::HashMap;
use std::io::Read;

/// Sentinel value stored in CsvRecord to represent a Java-null CSV field.
/// csvcli reads this and emits JSON `null` instead of a JSON string.
pub const NULL_VALUE_SENTINEL: &str = "\x01\x00NULL\x00\x01";

/// CSV parser, analogous to Java's CSVParser.
pub struct CsvParser<R: Read> {
    format: CsvFormat,
    lexer: Lexer<R>,
    header_map: Option<HashMap<String, usize>>,
    header_names: Vec<String>,
    record_number: u64,
    header_comment: Option<String>,
    trailer_comment: Option<String>,
    first_end_of_line: Option<String>,
    /// Pending comment to attach to the next record
    pending_comment: Option<String>,
    closed: bool,
    /// Total rows returned (for max_rows enforcement)
    rows_returned: u64,
}

impl<R: Read> CsvParser<R> {
    /// Create a new CsvParser from a reader and format.
    pub fn new(reader: R, format: CsvFormat) -> Result<Self> {
        let extended = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(extended, &format);
        let mut parser = CsvParser {
            format,
            lexer,
            header_map: None,
            header_names: Vec::new(),
            record_number: 0,
            header_comment: None,
            trailer_comment: None,
            first_end_of_line: None,
            pending_comment: None,
            closed: false,
            rows_returned: 0,
        };
        parser.init_headers()?;
        Ok(parser)
    }

    /// Parse a string and return a CsvParser.
    pub fn parse_str(input: &str, format: CsvFormat) -> Result<CsvParser<std::io::Cursor<Vec<u8>>>> {
        let cursor = std::io::Cursor::new(input.as_bytes().to_vec());
        CsvParser::new(cursor, format)
    }

    fn init_headers(&mut self) -> Result<()> {
        let fmt = self.format.clone();
        match fmt.get_header() {
            Some(headers) if !headers.is_empty() => {
                // Explicit headers provided: validate duplicates
                self.validate_header_names(headers)?;
                let mut map = HashMap::new();
                for (i, h) in headers.iter().enumerate() {
                    let key = if fmt.get_ignore_header_case() {
                        h.to_ascii_lowercase()
                    } else {
                        h.clone()
                    };
                    map.insert(key, i);
                }
                self.header_names = headers.to_vec();
                self.header_map = Some(map);
                // skip_header_record: consume first record from input
                if fmt.get_skip_header_record() {
                    self.next_record()?;
                }
            }
            Some(_) | None => {
                // Empty header array means first record is header
                // None means no headers
                // Check if empty vec (autogenerate from first record)
                let use_first_record = match fmt.get_header() {
                    Some(h) => h.is_empty(),
                    None => false,
                };
                if use_first_record {
                    // Read the first record as headers
                    if let Some(rec) = self.next_record()? {
                        let mut map = HashMap::new();
                        let mut names = Vec::new();
                        let values: Vec<String> = (0..rec.size()).map(|i| rec.get(i).to_string()).collect();
                        self.validate_header_names(&values)?;
                        for (i, name) in values.iter().enumerate() {
                            let key = if fmt.get_ignore_header_case() {
                                name.to_ascii_lowercase()
                            } else {
                                name.clone()
                            };
                            map.insert(key, i);
                            names.push(name.clone());
                        }
                        // Attach the comment from this record as header_comment if we have one
                        if let Some(c) = rec.get_comment() {
                            if self.header_comment.is_none() {
                                self.header_comment = Some(c.to_string());
                            }
                        }
                        self.header_names = names;
                        self.header_map = Some(map);
                    }
                }
            }
        }
        Ok(())
    }

    fn validate_header_names(&self, names: &[String]) -> Result<()> {
        let mode = self.format.get_duplicate_header_mode();
        if mode == DuplicateHeaderMode::AllowAll {
            return Ok(());
        }
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for name in names {
            let blank = name.trim().is_empty();
            let key = name.clone();
            let already = !seen.insert(key.clone());
            if already {
                let allow = mode == DuplicateHeaderMode::AllowEmpty && blank;
                if !allow {
                    return Err(CsvError::new(format!(
                        "The header contains a duplicate name: \"{}\" in {:?}. \
                         If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                        name, names
                    )));
                }
            }
        }
        Ok(())
    }

    /// Return the header map (name → column index).
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_ref()
    }

    /// Return the list of header names (in order).
    pub fn header_names(&self) -> &[String] {
        &self.header_names
    }

    /// Return the current line number.
    pub fn current_line_number(&self) -> u64 {
        self.lexer.line_number()
    }

    /// Return the total record number of the last record returned.
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Return the first end-of-line sequence seen.
    pub fn first_end_of_line(&self) -> Option<&str> {
        // Prefer lexer's EOL (set while reading), fall back to captured
        self.lexer.first_eol().or(self.first_end_of_line.as_deref())
    }

    /// Return all remaining records as a Vec.
    pub fn records(&mut self) -> Result<Vec<CsvRecord>> {
        let mut result = Vec::new();
        loop {
            match self.next() {
                Some(Ok(r)) => result.push(r),
                Some(Err(e)) => return Err(e),
                None => break,
            }
        }
        Ok(result)
    }

    /// Return the header comment text, if any.
    pub fn header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Return the trailer comment text, if any.
    pub fn trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Return true if the parser has been closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Close the parser.
    pub fn close(mut self) -> Result<()> {
        self.closed = true;
        Ok(())
    }

    /// Read the next record from the lexer. Returns None at EOF.
    fn next_record(&mut self) -> Result<Option<CsvRecord>> {
        let mut values: Vec<String> = Vec::new();
        let mut comment: Option<String> = None;
        let mut token = Token::new();

        // Check for pending comment from previous iteration
        let mut local_pending = self.pending_comment.take();

        loop {
            token.reset();
            self.lexer.next_token(&mut token)?;

            match token.type_ {
                TokenType::Comment => {
                    // Accumulate comment
                    let c = token.content.clone();
                    local_pending = Some(match local_pending {
                        Some(prev) => format!("{}\n{}", prev, c),
                        None => c,
                    });
                    // continue reading
                }
                TokenType::Token => {
                    let val = self.handle_value(&token);
                    values.push(val);
                }
                TokenType::EoRecord => {
                    let val = self.handle_value(&token);
                    values.push(val);
                    // End of record
                    self.record_number += 1;
                    let rec_num = self.record_number as i64;
                    let char_pos = self.lexer.character_position() as i64;

                    // Attach pending comment to this record
                    comment = local_pending.take();

                    // Check if this is a comment-before-first-record situation
                    // handled in caller

                    let header_pairs = self.build_header_pairs(values.len());
                    let rec = CsvRecord::with_header_pairs(
                        values, header_pairs, comment, rec_num, char_pos, 0,
                    );
                    return Ok(Some(rec));
                }
                TokenType::Eof => {
                    // If we have values, return the last record
                    if token.is_ready || !values.is_empty() {
                        let val = self.handle_value(&token);
                        values.push(val);
                        self.record_number += 1;
                        let rec_num = self.record_number as i64;
                        let char_pos = self.lexer.character_position() as i64;
                        comment = local_pending.take();
                        let header_pairs = self.build_header_pairs(values.len());
                        let rec = CsvRecord::with_header_pairs(
                            values, header_pairs, comment, rec_num, char_pos, 0,
                        );
                        return Ok(Some(rec));
                    }
                    // Pure EOF with nothing - save any trailing comment
                    if let Some(c) = local_pending {
                        self.trailer_comment = Some(c);
                    }
                    return Ok(None);
                }
                TokenType::Invalid => {
                    return Err(CsvError::new("Invalid token"));
                }
            }
        }
    }

    fn handle_value(&self, token: &Token) -> String {
        let mut val = token.content.clone();
        // Apply trim
        if self.format.get_trim() {
            val = val.trim().to_string();
        }
        // null_string mapping: if value equals the null string and is unquoted, it is null
        if let Some(null_str) = self.format.get_null_string() {
            if val == null_str && !token.is_quoted {
                return NULL_VALUE_SENTINEL.to_string();
            }
        }
        val
    }

    fn build_header_pairs(&self, _num_values: usize) -> Option<Vec<(String, usize)>> {
        self.header_map.as_ref().map(|_| {
            self.header_names
                .iter()
                .enumerate()
                .map(|(i, name)| (name.clone(), i))
                .collect()
        })
    }
}

impl<R: Read> Iterator for CsvParser<R> {
    type Item = Result<CsvRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.closed {
            return None;
        }
        // max_rows check
        let max = self.format.get_max_rows();
        if max > 0 && self.rows_returned >= max as u64 {
            return None;
        }
        match self.next_record() {
            Ok(Some(rec)) => {
                self.rows_returned += 1;
                Some(Ok(rec))
            }
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duplicate_header_mode::DuplicateHeaderMode;
    use crate::format::CsvFormat;

    type TestParser = CsvParser<std::io::Cursor<Vec<u8>>>;

    // --- Helper ---

    fn make_parser(input: &str, fmt: CsvFormat) -> TestParser {
        let cursor = std::io::Cursor::new(input.as_bytes().to_vec());
        CsvParser::new(cursor, fmt).expect("parser init failed")
    }

    fn parse(input: &str, fmt: CsvFormat) -> Vec<CsvRecord> {
        make_parser(input, fmt).records().expect("parse failed")
    }

    fn parse_fmt(input: &str, fmt: CsvFormat) -> TestParser {
        make_parser(input, fmt)
    }

    // --- Parser tests (parity against Java ref captured via ref.sh) ---

    /// Basic three-field CRLF.
    /// ref.sh: echo -n $'a,b,c\r\n' | ref.sh parse
    /// → {"records":[{"values":["a","b","c"],"comment":null,"recordNumber":1}],"firstEndOfLine":"\r\n"}
    #[test]
    fn test_basic_three_field_crlf() {
        let input = "a,b,c\r\n";
        let fmt = CsvFormat::default_format();
        let mut parser = parse_fmt(input, fmt);
        let recs = parser.records().unwrap();
        assert_eq!(recs.len(), 1);
        let r = &recs[0];
        assert_eq!(r.get(0), "a");
        assert_eq!(r.get(1), "b");
        assert_eq!(r.get(2), "c");
        assert_eq!(r.get_record_number(), 1);
        assert!(r.get_comment().is_none());
        assert_eq!(parser.first_end_of_line(), Some("\r\n"));
    }

    /// Quoted field with embedded comma and double-quote.
    /// ref.sh: printf '"a,b","c""d",e\r\n' | ref.sh parse
    /// → {"records":[{"values":["a,b","c\"d","e"],"comment":null,"recordNumber":1}],"firstEndOfLine":"\r\n"}
    #[test]
    fn test_quoted_field_comma_and_quote() {
        let input = "\"a,b\",\"c\"\"d\",e\r\n";
        let fmt = CsvFormat::default_format();
        let recs = parse(input, fmt);
        assert_eq!(recs.len(), 1);
        let r = &recs[0];
        assert_eq!(r.get(0), "a,b");
        assert_eq!(r.get(1), "c\"d");
        assert_eq!(r.get(2), "e");
        assert_eq!(r.get_record_number(), 1);
        assert!(r.get_comment().is_none());
    }

    /// Multiline quoted field (embedded LF).
    /// ref.sh: printf '"a\nb",c\r\n' | ref.sh parse
    /// → {"records":[{"values":["a\nb","c"],"comment":null,"recordNumber":1}],"firstEndOfLine":"\r\n"}
    #[test]
    fn test_multiline_quoted_field() {
        let input = "\"a\nb\",c\r\n";
        let fmt = CsvFormat::default_format();
        let recs = parse(input, fmt);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get(0), "a\nb");
        assert_eq!(recs[0].get(1), "c");
    }

    /// LF first_end_of_line (not CRLF).
    /// ref.sh: printf 'a,b\nc,d\n' | ref.sh parse
    /// → {"firstEndOfLine":"\n"}
    #[test]
    fn test_lf_first_end_of_line() {
        let input = "a,b\nc,d\n";
        let fmt = CsvFormat::default_format();
        let mut parser = parse_fmt(input, fmt);
        parser.records().unwrap();
        assert_eq!(parser.first_end_of_line(), Some("\n"));
    }

    /// Comment line attaches to the following record.
    /// ref.sh: printf '# comment\na,b\r\n' | ref.sh parse --comment '#'
    /// → {"records":[{"values":["a","b"],"comment":"comment","recordNumber":1}],"firstEndOfLine":"\r\n"}
    #[test]
    fn test_comment_attaches_to_next_record() {
        let input = "# comment\na,b\r\n";
        let fmt = CsvFormat::default_format()
            .builder()
            .set_comment_marker(Some('#'))
            .build()
            .unwrap();
        let recs = parse(input, fmt);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get(0), "a");
        assert_eq!(recs[0].get(1), "b");
        assert_eq!(recs[0].get_comment(), Some("comment"));
        assert_eq!(recs[0].get_record_number(), 1);
    }

    /// Default format ignores empty lines.
    /// ref.sh: printf 'a,b\r\n\r\nc,d\r\n' | ref.sh parse
    /// → {"records":[{"values":["a","b"],...},{"values":["c","d"],...}],"firstEndOfLine":"\r\n"}
    #[test]
    fn test_ignore_empty_lines_default() {
        let input = "a,b\r\n\r\nc,d\r\n";
        let fmt = CsvFormat::default_format(); // ignore_empty_lines = true
        let recs = parse(input, fmt);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].get(0), "a");
        assert_eq!(recs[1].get(0), "c");
    }

    /// max_rows enforcement.
    /// ref.sh: printf 'a\r\nb\r\nc\r\n' | ref.sh parse --max-rows 2
    /// → 3 records returned (ref.sh driver ignores max_rows), but Rust enforces it.
    /// The Rust implementation enforces max_rows=2 → only 2 records returned.
    #[test]
    fn test_max_rows() {
        let input = "a\r\nb\r\nc\r\n";
        let fmt = CsvFormat::default_format()
            .builder()
            .set_max_rows(2)
            .build()
            .unwrap();
        let recs = parse(input, fmt);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].get(0), "a");
        assert_eq!(recs[1].get(0), "b");
    }

    /// AllowAll duplicate header mode: no error on duplicate headers.
    /// ref.sh: printf '1,2\r\n' | ref.sh parse --header 'a,a' --duplicate-header-mode AllowAll
    /// → {"records":[{"values":["1","2"],...}],...}
    #[test]
    fn test_allow_all_duplicate_header() {
        let input = "1,2\r\n";
        let fmt = CsvFormat::default_format()
            .builder()
            .set_header(Some(vec!["a".to_string(), "a".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowAll)
            .build()
            .unwrap();
        let recs = parse(input, fmt);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get(0), "1");
        assert_eq!(recs[0].get(1), "2");
    }

    /// Disallow duplicate header mode: error on duplicate headers.
    /// The format builder's validate() catches duplicate explicit headers and returns an error.
    #[test]
    fn test_disallow_duplicate_header_errors() {
        let result = CsvFormat::default_format()
            .builder()
            .set_header(Some(vec!["a".to_string(), "a".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::Disallow)
            .build();
        assert!(result.is_err(), "Expected build error for duplicate headers with Disallow mode");
        let msg = format!("{}", result.unwrap_err());
        assert!(msg.contains("duplicate name"), "Error message should mention duplicate name");
    }

    /// AllowEmpty duplicate header mode: duplicate empty-string headers allowed.
    #[test]
    fn test_allow_empty_duplicate_header() {
        let input = "1,2\r\n";
        let fmt = CsvFormat::default_format()
            .builder()
            .set_header(Some(vec!["".to_string(), "".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowEmpty)
            .build()
            .unwrap();
        let cursor = std::io::Cursor::new(input.as_bytes().to_vec());
        let result: Result<TestParser> = CsvParser::new(cursor, fmt);
        assert!(result.is_ok(), "AllowEmpty should permit duplicate blank headers");
    }

    /// TDF format: ignore_surrounding_spaces trims whitespace around tab-delimited values.
    /// ref.sh: printf ' a \t b \r\n' | ref.sh parse --format TDF
    /// → {"records":[{"values":["a","b"],...}],...}
    #[test]
    fn test_tdf_ignore_surrounding_spaces() {
        let input = " a \t b \r\n";
        let fmt = CsvFormat::tdf();
        let recs = parse(input, fmt);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get(0), "a");
        assert_eq!(recs[0].get(1), "b");
    }

    /// Trailer comment: comment after last record becomes trailer_comment, not attached to a record.
    /// ref.sh: printf 'a,b\r\n# trail\r\n' | ref.sh parse --comment '#'
    /// → {"records":[{"values":["a","b"],"comment":null,"recordNumber":1}],...}
    #[test]
    fn test_trailer_comment() {
        let input = "a,b\r\n# trail\r\n";
        let fmt = CsvFormat::default_format()
            .builder()
            .set_comment_marker(Some('#'))
            .build()
            .unwrap();
        let mut parser = parse_fmt(input, fmt);
        let recs = parser.records().unwrap();
        assert_eq!(recs.len(), 1);
        assert!(recs[0].get_comment().is_none()); // comment is AFTER the record
        assert_eq!(parser.trailer_comment(), Some("trail"));
    }

    /// Header comment: comment before first record becomes header_comment when using auto-headers.
    /// ref.sh: printf '# hdr\na,b\r\n# trail\r\n' | ref.sh parse --comment '#'
    /// → {"records":[{"values":["a","b"],"comment":"hdr","recordNumber":1}],...}
    #[test]
    fn test_header_comment_attaches_to_first_record() {
        let input = "# hdr\na,b\r\n# trail\r\n";
        let fmt = CsvFormat::default_format()
            .builder()
            .set_comment_marker(Some('#'))
            .build()
            .unwrap();
        let mut parser = parse_fmt(input, fmt);
        let recs = parser.records().unwrap();
        assert_eq!(recs.len(), 1);
        // The # hdr comment before the first data record attaches to that record.
        assert_eq!(recs[0].get_comment(), Some("hdr"));
        assert_eq!(recs[0].get_record_number(), 1);
        // The trailing # trail goes to trailer_comment.
        assert_eq!(parser.trailer_comment(), Some("trail"));
    }

    /// skip_header_record with explicit headers: the first row in input is consumed as the header row.
    #[test]
    fn test_skip_header_record() {
        // Explicit headers h1,h2 and skip_header_record=true means first input row is consumed.
        let input = "h1,h2\r\na,b\r\n";
        let fmt = CsvFormat::default_format()
            .builder()
            .set_header(Some(vec!["h1".to_string(), "h2".to_string()]))
            .set_skip_header_record(true)
            .build()
            .unwrap();
        let recs = parse(input, fmt);
        // After skipping the header row (h1,h2), only (a,b) remains.
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get(0), "a");
        assert_eq!(recs[0].get(1), "b");
        assert_eq!(recs[0].get_record_number(), 2); // record 1 was the skipped header row
    }

    /// Auto-detect headers from first record (empty header vec).
    #[test]
    fn test_auto_detect_headers() {
        let input = "h1,h2\r\na,b\r\n";
        let fmt = CsvFormat::default_format()
            .builder()
            .set_header(Some(vec![])) // empty = auto-detect from first row
            .build()
            .unwrap();
        let recs = parse(input, fmt);
        // First row consumed as headers; only one data record.
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get_by_name("h1").unwrap(), "a");
        assert_eq!(recs[0].get_by_name("h2").unwrap(), "b");
    }

    /// Two records: record numbers are sequential.
    #[test]
    fn test_multiple_records_record_numbers() {
        let input = "a,b\r\nc,d\r\n";
        let fmt = CsvFormat::default_format();
        let recs = parse(input, fmt);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].get_record_number(), 1);
        assert_eq!(recs[1].get_record_number(), 2);
    }
}
