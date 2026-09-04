use std::io::{BufRead, BufReader, Cursor, Read};
use std::path::Path;
use std::fs::File;
use std::sync::Arc;

use indexmap::IndexMap;

use crate::error::{CsvError, Result};
use crate::extended_buffered_reader::ExtendedBufferedReader;
use crate::format::CSVFormat;
use crate::lexer::Lexer;
use crate::record::CSVRecord;
use crate::token::{Token, TokenType};

/// Parses CSV input according to a `CSVFormat`.
///
/// Mirrors Java's `org.apache.commons.csv.CSVParser`.
pub struct CSVParser<R: BufRead> {
    format: CSVFormat,
    lexer: Lexer<R>,
    /// Mapping from header name -> column index (None if no header defined).
    header_map: Option<Arc<IndexMap<String, usize>>>,
    /// The current record number (incremented on each yielded record).
    record_number: u64,
    /// Lexer offset when the parser does not start at the beginning of the source.
    character_offset: u64,
    /// Reusable token to reduce allocations.
    reusable_token: Token,
    /// Reusable record buffer.
    record_list: Vec<Option<String>>,
}

impl<R: BufRead> CSVParser<R> {
    // -----------------------------------------------------------------------
    // Internal constructor
    // -----------------------------------------------------------------------

    /// Create a new `CSVParser` from a `BufRead` source with offset/starting record.
    fn new_internal(
        reader: R,
        format: CSVFormat,
        character_offset: u64,
        starting_record_number: u64,
    ) -> Result<Self> {
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(format.clone(), ebr);
        let mut parser = CSVParser {
            format,
            lexer,
            header_map: None,
            record_number: 0,
            character_offset,
            reusable_token: Token::new(),
            record_list: Vec::new(),
        };
        // CRITICAL ORDER: initialize_header first, then wipe record_number
        let hdr = parser.initialize_header()?;
        parser.header_map = hdr.map(Arc::new);
        parser.record_number = starting_record_number - 1;
        parser.character_offset = character_offset;
        Ok(parser)
    }

    // -----------------------------------------------------------------------
    // Factory constructors
    // -----------------------------------------------------------------------

    /// Create a parser from any `BufRead`.
    pub fn new(reader: R, format: CSVFormat) -> Result<Self> {
        Self::new_internal(reader, format, 0, 1)
    }

    // -----------------------------------------------------------------------
    // Header initialization
    // -----------------------------------------------------------------------

    fn initialize_header(&mut self) -> Result<Option<IndexMap<String, usize>>> {
        let format_header = self.format.get_header();
        let format_header = match format_header {
            None => return Ok(None),
            Some(h) => h,
        };

        let ignore_case = self.format.get_ignore_header_case();
        let allow_missing = self.format.get_allow_missing_column_names();

        let mut hdr_map: IndexMap<String, usize> = IndexMap::new();

        let header_record: Option<Vec<Option<String>>>;
        if format_header.is_empty() {
            // Read the header from the first record
            let next = self.next_record()?;
            header_record = next.map(|r| r.values.clone());
        } else {
            if self.format.get_skip_header_record() {
                self.next_record()?;
            }
            header_record = Some(format_header.iter().map(|s| Some(s.clone())).collect());
        }

        if let Some(cols) = header_record {
            for (i, col) in cols.iter().enumerate() {
                let header: String = match col {
                    Some(s) => {
                        if ignore_case {
                            s.to_lowercase()
                        } else {
                            s.clone()
                        }
                    }
                    None => {
                        // null column name
                        if !allow_missing {
                            return Err(CsvError::Io(std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                format!(
                                    "The header contains a duplicate name: \"null\" in {:?}",
                                    cols
                                ),
                            )));
                        }
                        // store empty string key for null
                        String::new()
                    }
                };
                let already_contains = hdr_map.contains_key(&header);
                let empty_header = header.trim().is_empty();
                if already_contains && (!empty_header || !allow_missing) {
                    return Err(CsvError::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!(
                            "The header contains a duplicate name: \"{}\" in {:?}",
                            header, cols
                        ),
                    )));
                }
                hdr_map.insert(header, i);
            }
        }

        Ok(Some(hdr_map))
    }

    // -----------------------------------------------------------------------
    // Record building
    // -----------------------------------------------------------------------

    fn add_record_value(&mut self, last_record: bool) {
        let raw = std::mem::take(&mut self.reusable_token.content);
        let value = if self.format.get_trim() {
            raw.trim().to_string()
        } else {
            raw
        };
        // trailing delimiter: last field is empty -> skip
        if last_record && value.is_empty() && self.format.get_trailing_delimiter() {
            return;
        }
        let stored = match self.format.get_null_string() {
            Some(ns) if value == ns => None,
            _ => Some(value),
        };
        self.record_list.push(stored);
    }

    // -----------------------------------------------------------------------
    // Core parsing
    // -----------------------------------------------------------------------

    /// Parse the next record. Returns `None` at end of input.
    pub fn next_record(&mut self) -> Result<Option<CSVRecord>> {
        self.record_list.clear();
        let mut comment_buf: Option<String> = None;
        let start_char_position =
            self.lexer.get_character_position() + self.character_offset;

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;
            match self.reusable_token.token_type {
                TokenType::TOKEN => {
                    self.add_record_value(false);
                }
                TokenType::EORECORD => {
                    self.add_record_value(true);
                }
                TokenType::EOF => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    }
                }
                TokenType::INVALID => {
                    return Err(CsvError::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!(
                            "(line {}) invalid parse sequence",
                            self.lexer.get_current_line_number()
                        ),
                    )));
                }
                TokenType::COMMENT => {
                    let content = std::mem::take(&mut self.reusable_token.content);
                    match &mut comment_buf {
                        None => comment_buf = Some(content),
                        Some(buf) => {
                            buf.push('\n');
                            buf.push_str(&content);
                        }
                    }
                    // signal to continue the loop
                    self.reusable_token.token_type = TokenType::TOKEN;
                }
            }
            if self.reusable_token.token_type != TokenType::TOKEN {
                break;
            }
        }

        if self.record_list.is_empty() {
            return Ok(None);
        }

        self.record_number += 1;
        let values = std::mem::take(&mut self.record_list);
        let comment = comment_buf;
        let mapping = self.header_map.as_ref().map(|arc| (**arc).clone());

        let record = if self.format.get_mutable_records() {
            CSVRecord::new_mutable(values, mapping, comment, self.record_number, start_char_position)
        } else {
            CSVRecord::new(values, mapping, comment, self.record_number, start_char_position)
        };

        Ok(Some(record))
    }

    // -----------------------------------------------------------------------
    // Public API
    // -----------------------------------------------------------------------

    /// Parse all remaining records into a Vec.
    pub fn get_records(&mut self) -> Result<Vec<CSVRecord>> {
        let mut records = Vec::new();
        while let Some(rec) = self.next_record()? {
            records.push(rec);
        }
        Ok(records)
    }

    /// Returns the current line number in the input stream.
    pub fn get_current_line_number(&self) -> u64 {
        self.lexer.get_current_line_number()
    }

    /// Returns the first end-of-line string encountered.
    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.lexer.get_first_eol()
    }

    /// Returns a copy of the header map (column name -> 0-based index), or None.
    pub fn get_header_map(&self) -> Option<IndexMap<String, usize>> {
        self.header_map.as_ref().map(|arc| (**arc).clone())
    }

    /// Returns the current record number.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns true if the underlying reader is closed.
    pub fn is_closed(&self) -> bool {
        self.lexer.is_closed()
    }

    /// Close the parser.
    pub fn close(&mut self) {
        self.lexer.close();
    }
}

// -----------------------------------------------------------------------
// Factory functions (static parse methods from Java)
// -----------------------------------------------------------------------

/// Parse from a string.
pub fn parse_string(input: &str, format: CSVFormat) -> Result<CSVParser<BufReader<Cursor<Vec<u8>>>>> {
    let bytes = input.as_bytes().to_vec();
    let reader = BufReader::new(Cursor::new(bytes));
    CSVParser::new(reader, format)
}

/// Parse from raw bytes with a given encoding hint (UTF-8 assumed).
pub fn parse_bytes(input: Vec<u8>, format: CSVFormat) -> Result<CSVParser<BufReader<Cursor<Vec<u8>>>>> {
    let reader = BufReader::new(Cursor::new(input));
    CSVParser::new(reader, format)
}

/// Parse from a file path (UTF-8 assumed; charset param is a label only in Rust).
pub fn parse_path(path: &Path, format: CSVFormat) -> Result<CSVParser<BufReader<File>>> {
    let file = File::open(path).map_err(CsvError::Io)?;
    CSVParser::new(BufReader::new(file), format)
}

// -----------------------------------------------------------------------
// CSVParserBorrow — zero-copy bench path (holds &'a CSVFormat)
// -----------------------------------------------------------------------

/// A CSV parser that borrows the `CSVFormat` rather than owning it.
/// Use this in the bench hot-path to avoid per-iteration allocation.
pub struct CSVParserBorrow<'a, R: BufRead> {
    format: &'a CSVFormat,
    lexer: Lexer<R>,
    header_map: Option<Arc<IndexMap<String, usize>>>,
    record_number: u64,
    character_offset: u64,
    reusable_token: Token,
    record_list: Vec<Option<String>>,
}

impl<'a, R: BufRead> CSVParserBorrow<'a, R> {
    /// Create a new borrow-based parser.
    pub fn new(reader: R, format: &'a CSVFormat) -> Result<Self> {
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new_ref(format, ebr);
        let mut parser = CSVParserBorrow {
            format,
            lexer,
            header_map: None,
            record_number: 0,
            character_offset: 0,
            reusable_token: Token::new(),
            record_list: Vec::new(),
        };
        let hdr = parser.initialize_header()?;
        parser.header_map = hdr.map(Arc::new);
        parser.record_number = 0;
        Ok(parser)
    }

    fn initialize_header(&mut self) -> Result<Option<IndexMap<String, usize>>> {
        let format_header = self.format.get_header();
        let format_header = match format_header {
            None => return Ok(None),
            Some(h) => h,
        };
        let ignore_case = self.format.get_ignore_header_case();
        let allow_missing = self.format.get_allow_missing_column_names();
        let mut hdr_map: IndexMap<String, usize> = IndexMap::new();
        let header_record: Option<Vec<Option<String>>>;
        if format_header.is_empty() {
            let next = self.next_record()?;
            header_record = next.map(|r| r.values.clone());
        } else {
            if self.format.get_skip_header_record() {
                self.next_record()?;
            }
            header_record = Some(format_header.iter().map(|s| Some(s.clone())).collect());
        }
        if let Some(cols) = header_record {
            for (i, col) in cols.iter().enumerate() {
                let header: String = match col {
                    Some(s) => if ignore_case { s.to_lowercase() } else { s.clone() },
                    None => {
                        if !allow_missing {
                            return Err(CsvError::Io(std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                format!("The header contains a duplicate name: \"null\" in {:?}", cols),
                            )));
                        }
                        String::new()
                    }
                };
                let already_contains = hdr_map.contains_key(&header);
                let empty_header = header.trim().is_empty();
                if already_contains && (!empty_header || !allow_missing) {
                    return Err(CsvError::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("The header contains a duplicate name: \"{}\" in {:?}", header, cols),
                    )));
                }
                hdr_map.insert(header, i);
            }
        }
        Ok(Some(hdr_map))
    }

    fn add_record_value(&mut self, last_record: bool) {
        let raw = std::mem::take(&mut self.reusable_token.content);
        let value = if self.format.get_trim() { raw.trim().to_string() } else { raw };
        if last_record && value.is_empty() && self.format.get_trailing_delimiter() {
            return;
        }
        let stored = match self.format.get_null_string() {
            Some(ns) if value == ns => None,
            _ => Some(value),
        };
        self.record_list.push(stored);
    }

    /// Parse the next record. Returns `None` at end of input.
    pub fn next_record(&mut self) -> Result<Option<CSVRecord>> {
        self.record_list.clear();
        let mut comment_buf: Option<String> = None;
        let start_char_position = self.lexer.get_character_position() + self.character_offset;
        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;
            match self.reusable_token.token_type {
                TokenType::TOKEN => { self.add_record_value(false); }
                TokenType::EORECORD => { self.add_record_value(true); }
                TokenType::EOF => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    }
                }
                TokenType::INVALID => {
                    return Err(CsvError::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("(line {}) invalid parse sequence", self.lexer.get_current_line_number()),
                    )));
                }
                TokenType::COMMENT => {
                    let content = std::mem::take(&mut self.reusable_token.content);
                    match &mut comment_buf {
                        None => comment_buf = Some(content),
                        Some(buf) => { buf.push('\n'); buf.push_str(&content); }
                    }
                    self.reusable_token.token_type = TokenType::TOKEN;
                }
            }
            if self.reusable_token.token_type != TokenType::TOKEN {
                break;
            }
        }
        if self.record_list.is_empty() {
            return Ok(None);
        }
        self.record_number += 1;
        let values = std::mem::take(&mut self.record_list);
        let comment = comment_buf;
        let mapping = self.header_map.as_ref().map(|arc| (**arc).clone());
        Ok(Some(CSVRecord::new(values, mapping, comment, self.record_number, start_char_position)))
    }

    /// Parse all remaining records.
    pub fn get_records(&mut self) -> Result<Vec<CSVRecord>> {
        let mut records = Vec::new();
        while let Some(rec) = self.next_record()? {
            records.push(rec);
        }
        Ok(records)
    }

    /// Returns the header map.
    pub fn get_header_map(&self) -> Option<IndexMap<String, usize>> {
        self.header_map.as_ref().map(|arc| (**arc).clone())
    }
}

// -----------------------------------------------------------------------
// Iterator implementation
// -----------------------------------------------------------------------

impl<R: BufRead> Iterator for CSVParser<R> {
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
