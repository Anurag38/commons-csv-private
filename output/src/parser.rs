use std::collections::HashMap;
use std::io::{Read, Cursor};
use crate::error::CsvError;
use crate::format::CSVFormat;
use crate::record::CSVRecord;
use crate::lexer::Lexer;
use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};

/// CSV parser — produces CSVRecord values from a reader.
pub struct CSVParser<R: Read> {
    format: CSVFormat,
    lexer: Lexer<R>,
    /// Header map: ORIGINAL-case keys -> column index.
    header_map: Option<HashMap<String, usize>>,
    record_number: u64,
    character_offset: u64,
    closed: bool,
}

impl<R: Read> CSVParser<R> {
    pub fn new(reader: R, format: CSVFormat) -> Result<Self, CsvError> {
        Self::new_with_offset(reader, format, 0, 1)
    }

    pub fn new_with_offset(
        reader: R,
        format: CSVFormat,
        character_offset: u64,
        record_number: u64,
    ) -> Result<Self, CsvError> {
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(ebr, format.clone());
        let mut parser = CSVParser {
            format,
            lexer,
            header_map: None,
            record_number: 0, // temporary; reset after init_headers (Java sets recordNumber AFTER initializeHeader)
            character_offset,
            closed: false,
        };
        parser.init_headers()?;
        // Java sets `this.recordNumber = recordNumber - 1` AFTER initializeHeader(), so header
        // records consumed inside initializeHeader do NOT advance the data record counter.
        parser.record_number = record_number.saturating_sub(1);
        Ok(parser)
    }

    /// Returns a reference to the header map (original-case keys).
    pub fn get_header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_ref()
    }

    /// Returns a copy of the header map sorted by column index (original-case keys).
    pub fn get_header_map_copy(&self) -> Option<HashMap<String, usize>> {
        self.header_map.clone()
    }

    pub fn get_current_line_number(&self) -> u64 {
        self.lexer.get_current_line_number()
    }

    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    pub fn get_records(&mut self) -> Result<Vec<CSVRecord>, CsvError> {
        let mut records = Vec::new();
        loop {
            match self.next_record()? {
                Some(record) => records.push(record),
                None => break,
            }
        }
        Ok(records)
    }

    pub fn get_first_end_of_line(&self) -> Option<&str> {
        self.lexer.get_first_eol()
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn close(&mut self) {
        self.closed = true;
    }

    pub fn iter(&mut self) -> CSVParserIter<'_, R> {
        CSVParserIter { parser: self, failed: false }
    }

    pub fn next_record(&mut self) -> Result<Option<CSVRecord>, CsvError> {
        let start_char_position = self.lexer.get_character_position() + self.character_offset;
        let mut record_values: Vec<Option<String>> = Vec::new();
        let mut comment: Option<String> = None;
        let mut token = Token::new();

        loop {
            token.reset();
            self.lexer.next_token(&mut token)?;

            match token.token_type {
                TokenType::Token => {
                    self.add_record_value(&mut record_values, &token.content, false);
                }
                TokenType::EoRecord => {
                    self.add_record_value(&mut record_values, &token.content, true);
                    break;
                }
                TokenType::Eof => {
                    if token.is_ready {
                        self.add_record_value(&mut record_values, &token.content, true);
                    }
                    break;
                }
                TokenType::Invalid => {
                    return Err(CsvError::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!(
                            "(line {}) invalid parse sequence",
                            self.get_current_line_number()
                        ),
                    )));
                }
                TokenType::Comment => {
                    let c = token.content.clone();
                    comment = Some(match comment {
                        None => c,
                        Some(existing) => format!("{}\n{}", existing, c),
                    });
                    // continue to next token
                    continue;
                }
            }

            // Break out of loop after EoRecord / Eof (handled above with break/continue)
            // Token type: continue looping
            if token.token_type != TokenType::Token {
                break;
            }
        }

        if record_values.is_empty() {
            return Ok(None);
        }

        self.record_number += 1;
        let mapping = self.header_map.clone();
        let mut record = CSVRecord::new(
            record_values,
            mapping,
            comment,
            self.record_number,
            start_char_position,
        );
        if self.format.mutable_records {
            record = record.mutable();
        }
        Ok(Some(record))
    }

    fn add_record_value(&self, values: &mut Vec<Option<String>>, value: &str, last_record: bool) {
        let v = if self.format.trim {
            value.trim().to_string()
        } else {
            value.to_string()
        };

        // trailing delimiter: drop trailing empty value on last token
        if last_record && self.format.trailing_delimiter && v.is_empty() {
            return;
        }

        // null string substitution
        let opt = match &self.format.null_string {
            Some(ns) if &v == ns => None,
            _ => Some(v),
        };

        values.push(opt);
    }

    fn init_headers(&mut self) -> Result<(), CsvError> {
        match &self.format.header.clone() {
            None => {
                self.header_map = None;
            }
            Some(header_names) => {
                // LinkedHashMap equivalent: preserve insertion order; original-case keys
                let mut map: HashMap<String, usize> = HashMap::new();
                // Track insertion order for duplicate checking with ignoreHeaderCase
                let mut ordered_keys: Vec<String> = Vec::new();

                let names: Vec<String> = if header_names.is_empty() {
                    // Read first record as header
                    match self.next_record()? {
                        None => vec![],
                        Some(record) => record
                            .values
                            .into_iter()
                            .map(|v| v.unwrap_or_default())
                            .collect(),
                    }
                } else {
                    let names = header_names.clone();
                    if self.format.skip_header_record {
                        self.next_record()?;
                    }
                    names
                };

                for (i, name) in names.iter().enumerate() {
                    // FIX #3: match Java header.trim().isEmpty()
                    let empty_header = name.trim().is_empty();

                    // FIX #2: case-insensitive duplicate check, but store ORIGINAL-case key
                    let contains = if self.format.ignore_header_case {
                        let lower = name.to_lowercase();
                        ordered_keys.iter().any(|k| k.to_lowercase() == lower)
                    } else {
                        map.contains_key(name.as_str())
                    };

                    if contains && (!empty_header || !self.format.allow_missing_column_names) {
                        // FIX #1: Java Arrays.toString style: [a, b, c] (no element quotes)
                        return Err(CsvError::IllegalArgument(format!(
                            "The header contains a duplicate name: \"{}\" in [{}]",
                            name,
                            names.join(", ")
                        )));
                    }

                    if !contains || empty_header {
                        // Store ORIGINAL-case key
                        map.insert(name.clone(), i);
                        ordered_keys.push(name.clone());
                    }
                }

                self.header_map = Some(map);
            }
        }
        Ok(())
    }
}

impl CSVParser<Cursor<String>> {
    pub fn parse_string(input: String, format: CSVFormat) -> Result<Self, CsvError> {
        Self::new(Cursor::new(input), format)
    }
}

/// Iterator over records from a CSVParser.
pub struct CSVParserIter<'a, R: Read> {
    parser: &'a mut CSVParser<R>,
    failed: bool,
}

impl<'a, R: Read> Iterator for CSVParserIter<'a, R> {
    type Item = Result<CSVRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed || self.parser.is_closed() {
            return None;
        }
        match self.parser.next_record() {
            Ok(Some(record)) => Some(Ok(record)),
            Ok(None) => None,
            Err(e) => {
                self.failed = true;
                Some(Err(CsvError::IllegalState(format!(
                    "IOException during iteration: {}",
                    e
                ))))
            }
        }
    }
}
