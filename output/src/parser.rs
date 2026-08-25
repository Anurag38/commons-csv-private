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
