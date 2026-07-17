//! CSV parser — direct port of `org.apache.commons.csv.CSVParser`.
//!
//! Parses a character stream according to a [`CsvFormat`] into [`CsvRecord`]s.
//! Supports header handling (auto-discovered, explicit, and duplicate modes),
//! record numbering, comment collection (header/trailer/per-record), an
//! [`Iterator`] over records honouring `max_rows`, and bulk `get_records`.

use std::collections::HashMap;
use std::io::BufRead;
use std::rc::Rc;

use crate::constants::LF;
use crate::csv_exception::CsvError;
use crate::csv_format::CsvFormat;
use crate::csv_record::CsvRecord;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::extended_buffered_reader::ExtendedBufferedReader;
use crate::lexer::Lexer;
use crate::quote_mode::QuoteMode;
use crate::token::{Token, Type};

type Result<T> = std::result::Result<T, CsvError>;

/// Header information based on name and position.
struct Headers {
    /// Header column positions (0-based), shared with produced records. `None`
    /// if the format defines no header.
    header_map: Option<Rc<HashMap<String, usize>>>,
    /// Header names in column order (never contains null/absent names).
    header_names: Vec<String>,
}

/// Parses CSV input according to the specified [`CsvFormat`].
///
/// Generic over any `BufRead` source. Obtain instances via
/// [`CsvParser::new`], [`CsvParser::parse_str`], or the fluent
/// [`CsvFormat::parse`] shortcut.
pub struct CsvParser<R: BufRead> {
    format: CsvFormat,
    lexer: Lexer<R>,
    headers: Headers,
    header_comment: Option<String>,
    trailer_comment: Option<String>,
    /// A record buffer for `next_record`, grown and reused.
    record_list: Vec<String>,
    /// The next record number to assign (0 before the first record).
    record_number: u64,
    byte_offset: u64,
    character_offset: u64,
    reusable_token: Token,
    /// Number of records handed out by the iterator (for `max_rows`).
    record_count: u64,
    closed: bool,
}

impl<R: BufRead> CsvParser<R> {
    /// Constructs a new parser over `reader` using `format`, reading the header
    /// (if the format defines one) eagerly.
    pub fn new(format: CsvFormat, reader: R) -> Result<Self> {
        Self::builder(format, reader).build()
    }

    /// Returns a builder for finer control over offsets and record numbering.
    pub fn builder(format: CsvFormat, reader: R) -> CsvParserBuilder<R> {
        CsvParserBuilder::new(format, reader)
    }

    fn from_builder(b: CsvParserBuilder<R>) -> Result<Self> {
        let format = b.format;
        let ext = ExtendedBufferedReader::new(b.reader);
        let lexer = Lexer::new(&format, ext);
        let mut parser = CsvParser {
            format,
            lexer,
            headers: Headers { header_map: None, header_names: Vec::new() },
            header_comment: None,
            trailer_comment: None,
            record_list: Vec::new(),
            record_number: 0,
            byte_offset: if b.byte_offset != -1 { b.byte_offset as u64 } else { b.character_offset },
            character_offset: b.character_offset,
            reusable_token: Token::new(),
            record_count: 0,
            closed: false,
        };
        parser.headers = parser.create_headers()?;
        parser.record_number = b.record_number.saturating_sub(1);
        Ok(parser)
    }

    // ---- header handling ----------------------------------------------------

    fn create_headers(&mut self) -> Result<Headers> {
        let format_header = self.format.get_header();
        let mut header_map: Option<HashMap<String, usize>> = None;
        let mut header_names: Vec<String> = Vec::new();

        if let Some(fmt_header) = format_header {
            let mut map: HashMap<String, usize> = HashMap::new();
            let header_record: Option<Vec<String>>;
            if fmt_header.is_empty() {
                // read the header from the first line of the file
                if let Some(next) = self.next_record()? {
                    header_record = Some(next.values().to_vec());
                    self.header_comment = next.get_comment().map(str::to_string);
                } else {
                    header_record = None;
                }
            } else {
                if self.format.get_skip_header_record() {
                    if let Some(next) = self.next_record()? {
                        self.header_comment = next.get_comment().map(str::to_string);
                    }
                }
                header_record = Some(fmt_header);
            }

            if let Some(header_record) = header_record {
                let ignore_case = self.format.get_ignore_header_case();
                let mode = self.format.get_duplicate_header_mode();
                let duplicates_allowed = mode == DuplicateHeaderMode::AllowAll;
                let empty_duplicates_allowed = mode == DuplicateHeaderMode::AllowEmpty;
                let mut observed_missing = false;
                // Tracks normalized keys already seen (for duplicate detection).
                for (i, header) in header_record.iter().enumerate() {
                    let blank_header = is_blank(header);
                    if blank_header && !self.format.get_allow_missing_column_names() {
                        return Err(CsvError::parse(format!(
                            "A header name is missing in {:?}",
                            header_record
                        )));
                    }
                    let contains_header = if blank_header {
                        observed_missing
                    } else {
                        contains_key(&map, header, ignore_case)
                    };
                    if contains_header
                        && !duplicates_allowed
                        && !(blank_header && empty_duplicates_allowed)
                    {
                        return Err(CsvError::parse(format!(
                            "The header contains a duplicate name: \"{}\" in {:?}. If this is valid then use CsvFormat::Builder::set_duplicate_header_mode().",
                            header, header_record
                        )));
                    }
                    observed_missing |= blank_header;
                    // header is always non-null in Rust (String); Java skips
                    // only genuine nulls, so we always insert here.
                    let key = normalize(header, ignore_case);
                    map.insert(key, i);
                    header_names.push(header.clone());
                }
                header_map = Some(map);
            }
        }

        Ok(Headers {
            header_map: header_map.map(Rc::new),
            header_names,
        })
    }

    // ---- accessors ----------------------------------------------------------

    /// Gets the current line number in the input stream.
    pub fn get_current_line_number(&self) -> u64 {
        self.lexer.get_current_line_number()
    }

    /// Gets the first end-of-line string encountered, if any.
    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.lexer.get_first_eol()
    }

    /// Gets the header comment (appears before the header record), if any.
    pub fn get_header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Returns true if a header comment was seen.
    pub fn has_header_comment(&self) -> bool {
        self.header_comment.is_some()
    }

    /// Gets the trailer comment (between the last record and EOF), if any.
    pub fn get_trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Returns true if a trailer comment was seen.
    pub fn has_trailer_comment(&self) -> bool {
        self.trailer_comment.is_some()
    }

    /// Gets a copy of the header map (name -> 0-based index), or `None` if the
    /// format defines no header.
    pub fn get_header_map(&self) -> Option<HashMap<String, usize>> {
        self.headers
            .header_map
            .as_ref()
            .map(|m| (**m).clone())
    }

    /// Gets the header names in column order.
    pub fn get_header_names(&self) -> &[String] {
        &self.headers.header_names
    }

    /// Gets the current record number (0 before the first record is read).
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Tests whether this parser is closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Closes the parser.
    pub fn close(&mut self) {
        self.closed = true;
    }

    fn is_strict_quote_mode(&self) -> bool {
        matches!(
            self.format.get_quote_mode(),
            Some(QuoteMode::AllNonNull) | Some(QuoteMode::NonNumeric)
        )
    }

    // ---- record value handling ----------------------------------------------

    fn add_record_value(&mut self, last_record: bool) {
        let raw = self.reusable_token.content.clone();
        let input = if self.format.get_trim() {
            CsvFormat::trim_str(&raw).to_string()
        } else {
            raw
        };
        if last_record
            && input.is_empty()
            && self.format.get_trailing_delimiter()
            && !self.reusable_token.is_quoted
        {
            return;
        }
        match self.handle_null(&input) {
            // Java uses null; here a "null" field becomes the empty string, but
            // the Java reference stores Java null. We model absent/null as
            // empty string to preserve `String`-typed records.
            None => self.record_list.push(String::new()),
            Some(v) => self.record_list.push(v),
        }
    }

    /// Mirrors `handleNull`: returns `None` when the field is parsed as null.
    fn handle_null(&self, input: &str) -> Option<String> {
        let is_quoted = self.reusable_token.is_quoted;
        let null_string = self.format.get_null_string();
        let strict = self.is_strict_quote_mode();
        if Some(input) == null_string {
            if strict && is_quoted {
                return Some(input.to_string());
            }
            return None;
        }
        if strict && null_string.is_none() && input.is_empty() && !is_quoted {
            return None;
        }
        Some(input.to_string())
    }

    // ---- main parse loop -----------------------------------------------------

    /// Parses the next record. Returns `Ok(None)` at end of stream.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>> {
        self.record_list.clear();
        let mut comment: Option<String> = None;
        let start_char_position = self.lexer.get_character_position() + self.character_offset;
        let start_byte_position = self.lexer.get_bytes_read() + self.byte_offset;

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;
            match self.reusable_token.token_type {
                Type::Token => {
                    self.add_record_value(false);
                }
                Type::EoRecord => {
                    self.add_record_value(true);
                }
                Type::Eof => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    } else if let Some(ref c) = comment {
                        self.trailer_comment = Some(c.clone());
                    }
                }
                Type::Invalid => {
                    return Err(CsvError::parse(format!(
                        "(line {}) invalid parse sequence",
                        self.get_current_line_number()
                    )));
                }
                Type::Comment => {
                    match comment {
                        None => comment = Some(String::new()),
                        Some(ref mut c) => c.push(LF),
                    }
                    if let Some(ref mut c) = comment {
                        c.push_str(&self.reusable_token.content);
                    }
                    self.reusable_token.token_type = Type::Token; // read another token
                }
            }
            if self.reusable_token.token_type != Type::Token {
                break;
            }
        }

        if !self.record_list.is_empty() {
            self.record_number += 1;
            let values = std::mem::take(&mut self.record_list);
            let record = CsvRecord::new(
                values,
                self.headers.header_map.clone(),
                comment,
                self.record_number,
                start_char_position,
                start_byte_position,
            );
            Ok(Some(record))
        } else {
            Ok(None)
        }
    }

    /// Gets the next record honouring the format's `max_rows`, tracking the
    /// per-parser record count (mirrors the Java iterator's `getNextRecord`).
    fn get_next_record(&mut self) -> Result<Option<CsvRecord>> {
        if !use_row(&self.format, self.record_count + 1) {
            return Ok(None);
        }
        let record = self.next_record()?;
        if record.is_some() {
            self.record_count += 1;
        }
        Ok(record)
    }

    /// Returns an iterator over the remaining records.
    ///
    /// A parse error is surfaced by ending the iteration (matching a `null`
    /// return); use [`CsvParser::next_record`] directly to observe errors.
    pub fn iter(&mut self) -> CsvRecordIter<'_, R> {
        CsvRecordIter { parser: self }
    }

    /// Parses all remaining records into memory (honours `max_rows`).
    pub fn get_records(&mut self) -> Result<Vec<CsvRecord>> {
        let mut out = Vec::new();
        while let Some(record) = self.get_next_record()? {
            out.push(record);
        }
        Ok(out)
    }
}

/// Iterator over records of a [`CsvParser`], honouring `max_rows`.
pub struct CsvRecordIter<'a, R: BufRead> {
    parser: &'a mut CsvParser<R>,
}

impl<'a, R: BufRead> Iterator for CsvRecordIter<'a, R> {
    type Item = CsvRecord;

    fn next(&mut self) -> Option<CsvRecord> {
        if self.parser.is_closed() {
            return None;
        }
        self.parser.get_next_record().ok().flatten()
    }
}

/// Builder for [`CsvParser`], mirroring `CSVParser.Builder`.
pub struct CsvParserBuilder<R: BufRead> {
    format: CsvFormat,
    reader: R,
    byte_offset: i64,
    character_offset: u64,
    record_number: u64,
}

impl<R: BufRead> CsvParserBuilder<R> {
    fn new(format: CsvFormat, reader: R) -> Self {
        CsvParserBuilder {
            format,
            reader,
            byte_offset: -1,
            character_offset: 0,
            record_number: 1,
        }
    }

    /// Sets the lexer byte offset (-1 reuses the character offset).
    pub fn set_byte_offset(mut self, byte_offset: i64) -> Self {
        self.byte_offset = byte_offset;
        self
    }

    /// Sets the lexer character offset.
    pub fn set_character_offset(mut self, character_offset: u64) -> Self {
        self.character_offset = character_offset;
        self
    }

    /// Sets the next record number to assign (defaults to 1).
    pub fn set_record_number(mut self, record_number: u64) -> Self {
        self.record_number = record_number;
        self
    }

    /// Builds the parser.
    pub fn build(self) -> Result<CsvParser<R>> {
        CsvParser::from_builder(self)
    }
}

// ---- CsvFormat::parse factory (kept here to break the module cycle) ---------

impl CsvFormat {
    /// Creates a [`CsvParser`] over `reader` using this format — the fluent
    /// equivalent of `CSVFormat.parse(Reader)`.
    pub fn parse<R: BufRead>(&self, reader: R) -> Result<CsvParser<R>> {
        CsvParser::new(self.clone(), reader)
    }
}

impl CsvParser<std::io::BufReader<std::io::Cursor<Vec<u8>>>> {
    /// Convenience: parse an in-memory string with `format`.
    pub fn parse_str(input: &str, format: CsvFormat) -> Result<Self> {
        let reader = std::io::BufReader::new(std::io::Cursor::new(input.as_bytes().to_vec()));
        CsvParser::new(format, reader)
    }
}

// ---- free helpers -----------------------------------------------------------

/// Mirrors `CSVFormat.isBlank`: null/empty/whitespace-only.
fn is_blank(s: &str) -> bool {
    s.trim().is_empty()
}

/// Mirrors `CSVFormat.useRow`: `maxRows <= 0 || row <= maxRows`.
fn use_row(format: &CsvFormat, row: u64) -> bool {
    let max = format.get_max_rows();
    max <= 0 || (row as i64) <= max
}

fn normalize(key: &str, ignore_case: bool) -> String {
    if ignore_case {
        key.to_lowercase()
    } else {
        key.to_string()
    }
}

fn contains_key(map: &HashMap<String, usize>, key: &str, ignore_case: bool) -> bool {
    map.contains_key(&normalize(key, ignore_case))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_format::CsvFormat;

    fn parse(input: &str, format: CsvFormat) -> CsvParser<std::io::BufReader<std::io::Cursor<Vec<u8>>>> {
        CsvParser::parse_str(input, format).unwrap()
    }

    fn records(input: &str, format: CsvFormat) -> Vec<Vec<String>> {
        let mut p = parse(input, format);
        p.get_records()
            .unwrap()
            .into_iter()
            .map(|r| r.values().to_vec())
            .collect()
    }

    // ---- basic parsing ------------------------------------------------------

    #[test]
    fn parses_two_records() {
        let recs = records("a,b,c\nx,y,z", CsvFormat::default_format());
        assert_eq!(recs, vec![
            vec!["a", "b", "c"],
            vec!["x", "y", "z"],
        ]);
    }

    #[test]
    fn single_field() {
        let recs = records("hello", CsvFormat::default_format());
        assert_eq!(recs, vec![vec!["hello"]]);
    }

    #[test]
    fn empty_input_yields_no_records() {
        let recs = records("", CsvFormat::default_format());
        assert!(recs.is_empty());
    }

    #[test]
    fn quoted_fields_with_embedded_delimiter_and_newline() {
        let recs = records("\"a,b\",\"c\nd\"", CsvFormat::default_format());
        assert_eq!(recs, vec![vec!["a,b", "c\nd"]]);
    }

    #[test]
    fn empty_field_between_delimiters() {
        let recs = records("a,,b", CsvFormat::default_format());
        assert_eq!(recs, vec![vec!["a", "", "b"]]);
    }

    #[test]
    fn crlf_line_endings() {
        let recs = records("a,b\r\nc,d", CsvFormat::rfc4180());
        assert_eq!(recs, vec![vec!["a", "b"], vec!["c", "d"]]);
    }

    // ---- record numbers -----------------------------------------------------

    #[test]
    fn record_numbers_increment() {
        let mut p = parse("a\nb\nc", CsvFormat::rfc4180());
        let recs = p.get_records().unwrap();
        assert_eq!(recs[0].get_record_number(), 1);
        assert_eq!(recs[1].get_record_number(), 2);
        assert_eq!(recs[2].get_record_number(), 3);
    }

    #[test]
    fn record_number_reflects_last_read() {
        let mut p = parse("a\nb", CsvFormat::rfc4180());
        assert_eq!(p.get_record_number(), 0);
        p.next_record().unwrap();
        assert_eq!(p.get_record_number(), 1);
        p.next_record().unwrap();
        assert_eq!(p.get_record_number(), 2);
    }

    #[test]
    fn builder_sets_starting_record_number() {
        let reader = std::io::BufReader::new(std::io::Cursor::new(b"a\nb".to_vec()));
        let mut p = CsvParser::builder(CsvFormat::rfc4180(), reader)
            .set_record_number(10)
            .build()
            .unwrap();
        let recs = p.get_records().unwrap();
        assert_eq!(recs[0].get_record_number(), 10);
        assert_eq!(recs[1].get_record_number(), 11);
    }

    // ---- header handling: auto ---------------------------------------------

    fn with_auto_header(input: &str) -> CsvParser<std::io::BufReader<std::io::Cursor<Vec<u8>>>> {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_header(Some(vec![])) // empty => read first line
            .build()
            .unwrap();
        parse(input, fmt)
    }

    #[test]
    fn auto_header_reads_first_line() {
        let mut p = with_auto_header("A,B,C\n1,2,3");
        assert_eq!(p.get_header_names(), &["A", "B", "C"]);
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get_by_name("A"), Ok("1"));
        assert_eq!(recs[0].get_by_name("C"), Ok("3"));
        // header row is not itself a record
        assert_eq!(recs[0].get_record_number(), 1);
    }

    #[test]
    fn header_map_exposed() {
        let p = with_auto_header("x,y\n1,2");
        let map = p.get_header_map().unwrap();
        assert_eq!(map.get("x"), Some(&0));
        assert_eq!(map.get("y"), Some(&1));
    }

    // ---- header handling: explicit -----------------------------------------

    #[test]
    fn explicit_header_no_skip_treats_first_line_as_data() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_header(Some(vec!["h1".into(), "h2".into()]))
            .build()
            .unwrap();
        let mut p = parse("1,2\n3,4", fmt);
        assert_eq!(p.get_header_names(), &["h1", "h2"]);
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].get_by_name("h1"), Ok("1"));
    }

    #[test]
    fn explicit_header_with_skip_drops_first_line() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_header(Some(vec!["h1".into(), "h2".into()]))
            .set_skip_header_record(true)
            .build()
            .unwrap();
        let mut p = parse("ignored1,ignored2\n3,4", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get_by_name("h1"), Ok("3"));
    }

    // ---- header handling: duplicates ---------------------------------------

    #[test]
    fn duplicate_header_disallow_errors() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_header(Some(vec![]))
            .set_duplicate_header_mode(DuplicateHeaderMode::Disallow)
            .build()
            .unwrap();
        let err = CsvParser::parse_str("a,a\n1,2", fmt);
        assert!(err.is_err());
    }

    #[test]
    fn duplicate_header_allow_all_ok() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_header(Some(vec![]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowAll)
            .build()
            .unwrap();
        let p = CsvParser::parse_str("a,a\n1,2", fmt);
        assert!(p.is_ok());
    }

    #[test]
    fn duplicate_empty_header_allow_empty_ok_but_nonempty_errors() {
        // ALLOW_EMPTY: two blank headers ok
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .set_header(Some(vec![]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowEmpty)
            .build()
            .unwrap();
        assert!(CsvParser::parse_str("a,,\n1,2,3", fmt).is_ok());

        let fmt2 = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_header(Some(vec![]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowEmpty)
            .build()
            .unwrap();
        assert!(CsvParser::parse_str("a,a\n1,2", fmt2).is_err());
    }

    #[test]
    fn missing_column_name_errors_when_disallowed() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_header(Some(vec![]))
            .set_duplicate_header_mode(DuplicateHeaderMode::Disallow)
            .build()
            .unwrap();
        // blank header, allow_missing_column_names defaults false
        assert!(CsvParser::parse_str("a,\n1,2", fmt).is_err());
    }

    // ---- comments -----------------------------------------------------------

    #[test]
    fn record_comment_collected() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_comment_marker(Some('#'))
            .unwrap()
            .build()
            .unwrap();
        let mut p = parse("# a comment\nx,y", fmt);
        let recs = p.get_records().unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get_comment(), Some("a comment"));
    }

    #[test]
    fn trailer_comment_collected() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_comment_marker(Some('#'))
            .unwrap()
            .build()
            .unwrap();
        let mut p = parse("x,y\n# trailing", fmt);
        let _ = p.get_records().unwrap();
        assert!(p.has_trailer_comment());
        assert_eq!(p.get_trailer_comment(), Some("trailing"));
    }

    #[test]
    fn header_comment_collected_for_auto_header() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_comment_marker(Some('#'))
            .unwrap()
            .set_header(Some(vec![]))
            .build()
            .unwrap();
        let p = parse("# hdr comment\nA,B\n1,2", fmt);
        assert!(p.has_header_comment());
        assert_eq!(p.get_header_comment(), Some("hdr comment"));
        assert_eq!(p.get_header_names(), &["A", "B"]);
    }

    // ---- iterator -----------------------------------------------------------

    #[test]
    fn iterator_yields_all_records() {
        let mut p = parse("a\nb\nc", CsvFormat::rfc4180());
        let collected: Vec<String> = p.iter().map(|r| r.values()[0].clone()).collect();
        assert_eq!(collected, vec!["a", "b", "c"]);
    }

    #[test]
    fn iterator_stops_when_closed() {
        let mut p = parse("a\nb\nc", CsvFormat::rfc4180());
        p.close();
        let mut it = p.iter();
        assert!(it.next().is_none());
    }

    // ---- max_rows -----------------------------------------------------------

    #[test]
    fn max_rows_limits_records() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_max_rows(2)
            .build()
            .unwrap();
        let recs = records("a\nb\nc\nd", fmt);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs, vec![vec!["a"], vec!["b"]]);
    }

    // ---- trailing delimiter & trim -----------------------------------------

    #[test]
    fn trailing_delimiter_drops_empty_field() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_trailing_delimiter(true)
            .build()
            .unwrap();
        let recs = records("a,b,", fmt);
        assert_eq!(recs, vec![vec!["a", "b"]]);
    }

    #[test]
    fn quoted_empty_field_kept_with_trailing_delimiter() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_trailing_delimiter(true)
            .build()
            .unwrap();
        // quoted empty final field is a real value, not a trailing delimiter
        let recs = records("a,\"\"", fmt);
        assert_eq!(recs, vec![vec!["a", ""]]);
    }

    #[test]
    fn trim_trims_fields() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_trim(true)
            .build()
            .unwrap();
        let recs = records("  a  ,  b  ", fmt);
        assert_eq!(recs, vec![vec!["a", "b"]]);
    }

    // ---- null string / strict quote mode ------------------------------------

    #[test]
    fn null_string_maps_unquoted_to_null() {
        // AllNonNull strict mode: "NULL" unquoted with nullString=NULL -> null
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_null_string(Some("NULL".into()))
            .set_quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap();
        let mut p = parse("NULL,x", fmt);
        let recs = p.get_records().unwrap();
        // null field is modeled as empty string in this port
        assert_eq!(recs[0].get(0), Some(""));
        assert_eq!(recs[0].get(1), Some("x"));
    }

    // ---- line number & first eol --------------------------------------------

    #[test]
    fn first_end_of_line_reported() {
        let mut p = parse("a,b\r\nc,d", CsvFormat::rfc4180());
        let _ = p.get_records().unwrap();
        assert_eq!(p.get_first_end_of_line(), Some("\r\n"));
    }

    // ---- CsvFormat::parse fluent factory ------------------------------------

    #[test]
    fn csv_format_parse_factory_end_to_end() {
        let reader = std::io::BufReader::new(std::io::Cursor::new(b"a,b\nc,d".to_vec()));
        let mut p = CsvFormat::rfc4180().parse(reader).unwrap();
        let recs: Vec<Vec<String>> =
            p.get_records().unwrap().into_iter().map(|r| r.values().to_vec()).collect();
        assert_eq!(recs, vec![vec!["a", "b"], vec!["c", "d"]]);
    }

    #[test]
    fn excel_format_end_to_end() {
        let recs = records("a,b\nc,d", CsvFormat::excel());
        assert_eq!(recs, vec![vec!["a", "b"], vec!["c", "d"]]);
    }

    #[test]
    fn ignore_empty_lines_default_skips_blank_lines() {
        let recs = records("a\n\n\nb", CsvFormat::default_format());
        assert_eq!(recs, vec![vec!["a"], vec!["b"]]);
    }
}
