// Port of CSVParser.java

use std::collections::HashMap;
use std::io::Read;
use crate::format::CSVFormat;
use crate::lexer::Lexer;
use crate::reader::ExtendedBufferedReader;
use crate::record::CSVRecord;
use crate::token::{Token, TokenType};
use crate::{CsvError, Result};

/// Parses CSV input according to a CSVFormat.
pub struct CSVParser<R: Read> {
    format: CSVFormat,
    lexer: Lexer<R>,
    reusable_token: Token,
    record_number: u64,
    header_map: Option<HashMap<String, usize>>,
    character_offset: u64,
}

impl<R: Read> CSVParser<R> {
    /// Creates a new CSVParser reading from `reader` with the given format.
    pub fn new(reader: R, format: CSVFormat) -> Result<Self> {
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(&format, ebr);
        let mut parser = CSVParser {
            format,
            lexer,
            reusable_token: Token::new(),
            record_number: 0,
            header_map: None,
            character_offset: 0,
        };
        parser.header_map = parser.initialize_header()?;
        Ok(parser)
    }

    fn initialize_header(&mut self) -> Result<Option<HashMap<String, usize>>> {
        // If no header is configured, return None
        let header = match &self.format.header {
            Some(h) => h.clone(),
            None => {
                // If skip_header_record is true without header, skip first record
                if self.format.skip_header_record {
                    self.next_record()?;
                }
                return Ok(None);
            }
        };

        // If header is empty slice, read from first record (firstRecordAsHeader)
        let names: Vec<String> = if header.is_empty() {
            // Read the first record as header (it's consumed here)
            match self.next_record()? {
                Some(rec) => {
                    (0..rec.size())
                        .filter_map(|i| rec.get(i).map(|s| s.to_string()))
                        .collect()
                }
                None => vec![],
            }
        } else {
            // Explicit headers provided; skip first data row if requested
            if self.format.skip_header_record {
                self.next_record()?;
            }
            header
        };

        // Build header map, validating duplicates and missing names.
        // Matches Java initializeHeader() exactly:
        //   TreeMap(CASE_INSENSITIVE_ORDER) when ignoreHeaderCase, else LinkedHashMap.
        //   Throws IllegalArgumentException if containsKey(header) && (!emptyHeader || !allowMissing).
        //
        // We store original-case keys (matching Java TreeMap behavior).
        // For case-insensitive containsKey, we use a lowercase seen-set.
        let allow_missing = self.format.allow_missing_column_names;
        let ignore_case = self.format.ignore_header_case;
        let mut map: HashMap<String, usize> = HashMap::new();
        // seen_keys tracks what's in the map (case-folded when ignore_case)
        let mut seen_keys: std::collections::HashSet<String> = std::collections::HashSet::new();
        let names_display: Vec<String> = names.clone();
        for (i, name) in names.iter().enumerate() {
            let empty_header = name.trim().is_empty();
            let lookup = if ignore_case { name.to_lowercase() } else { name.clone() };
            let contains_header = seen_keys.contains(&lookup);
            // Java: if (containsHeader && (!emptyHeader || !allowMissingColumnNames)) throw
            if contains_header && (!empty_header || !allow_missing) {
                return Err(CsvError::InvalidFormat(format!(
                    "The header contains a duplicate name: \"{}\" in {:?}",
                    name, names_display
                )));
            }
            // Java uses put() which overwrites; we do the same
            map.insert(name.clone(), i);
            seen_keys.insert(lookup);
        }
        Ok(Some(map))
    }

    /// Returns the header map (column name → index), if any.
    pub fn get_header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_ref()
    }

    /// Returns the current record number.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the current line number.
    pub fn get_current_line_number(&self) -> u64 {
        self.lexer.get_current_line_number()
    }

    /// Iterates over all records, collecting them into a Vec.
    pub fn get_records(mut self) -> Result<Vec<CSVRecord>> {
        let mut records = Vec::new();
        while let Some(rec) = self.next_record()? {
            records.push(rec);
        }
        Ok(records)
    }

    fn next_record(&mut self) -> Result<Option<CSVRecord>> {
        let mut record_list: Vec<String> = Vec::new();
        let mut sb: Option<String> = None;
        let start_char_position = self.lexer.get_character_position() + self.character_offset;

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;

            match self.reusable_token.token_type {
                TokenType::Token => {
                    self.add_record_value(&mut record_list, false);
                }
                TokenType::EoRecord => {
                    self.add_record_value(&mut record_list, true);
                    break;
                }
                TokenType::Eof => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(&mut record_list, true);
                    }
                    break;
                }
                TokenType::Invalid => {
                    return Err(CsvError::Parse(format!(
                        "(line {}) invalid parse sequence",
                        self.get_current_line_number()
                    )));
                }
                TokenType::Comment => {
                    let content = self.reusable_token.content.clone();
                    match sb {
                        None => sb = Some(content),
                        Some(ref mut s) => {
                            s.push('\n');
                            s.push_str(&content);
                        }
                    }
                    // Read another token (treat as TOKEN type to continue loop)
                    self.reusable_token.token_type = TokenType::Token;
                    continue;
                }
            }

            if self.reusable_token.token_type != TokenType::Token {
                break;
            }
        }

        if !record_list.is_empty() {
            self.record_number += 1;
            let comment = sb;
            let record = CSVRecord::new(
                record_list,
                self.header_map.clone(),
                comment,
                self.record_number,
                start_char_position,
            );
            Ok(Some(record))
        } else {
            Ok(None)
        }
    }

    fn add_record_value(&self, record_list: &mut Vec<String>, last_record: bool) {
        let input = &self.reusable_token.content;
        let input_clean = if self.format.trim {
            input.trim().to_string()
        } else {
            input.clone()
        };
        if last_record && input_clean.is_empty() && self.format.trailing_delimiter {
            return;
        }
        let null_string = self.format.null_string.as_deref();
        if null_string.map(|ns| ns == input_clean).unwrap_or(false) {
            // null string -> could push None, but CSVRecord uses String; use empty or marker
            // Java pushes null; we represent null as empty string here since String is non-nullable
            record_list.push(String::new());
        } else {
            record_list.push(input_clean);
        }
    }
}

impl<R: Read> Iterator for CSVParser<R> {
    type Item = Result<CSVRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.next_record() {
            Ok(Some(rec)) => Some(Ok(rec)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}
