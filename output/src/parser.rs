use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use encoding_rs;

use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::{CsvError, CsvResult};
use crate::ext_reader::ExtendedBufferedReader;
use crate::format::CSVFormat;
use crate::lexer::Lexer;
use crate::quote_mode::QuoteMode;
use crate::record::CSVRecord;
use crate::token::{Token, TokenType};

/// Builder for CSVParser. Mirrors Java's CSVParser.Builder.
pub struct CSVParserBuilder {
    pub(crate) format: Option<CSVFormat>,
    pub(crate) reader: Option<Box<dyn io::Read>>,
    pub(crate) character_offset: u64,
    pub(crate) record_number: u64,
    pub(crate) track_bytes: bool,
    pub(crate) charset: String,
    pub(crate) byte_offset: u64,
    pub(crate) raw_bytes: Option<Vec<u8>>,
}

impl CSVParserBuilder {
    pub fn new() -> Self {
        CSVParserBuilder {
            format: None,
            reader: None,
            character_offset: 0,
            record_number: 1,
            track_bytes: false,
            charset: "UTF-8".to_string(),
            byte_offset: 0,
            raw_bytes: None,
        }
    }

    pub fn set_format(mut self, format: CSVFormat) -> Self {
        self.format = Some(format);
        self
    }

    pub fn set_reader(mut self, reader: impl io::Read + 'static) -> Self {
        self.reader = Some(Box::new(reader));
        self
    }

    pub fn set_character_offset(mut self, offset: u64) -> Self {
        self.character_offset = offset;
        self
    }

    pub fn set_record_number(mut self, n: u64) -> Self {
        self.record_number = n;
        self
    }

    pub fn set_track_bytes(mut self, v: bool) -> Self {
        self.track_bytes = v;
        self
    }

    pub fn set_charset(mut self, charset: &str) -> Self {
        self.charset = charset.to_string();
        self
    }

    pub fn set_byte_offset(mut self, offset: u64) -> Self {
        self.byte_offset = offset;
        self
    }

    /// Build and return the CSVParser.
    pub fn get(self) -> CsvResult<CSVParser> {
        let format = self.format.unwrap_or_else(CSVFormat::default_format);
        let reader = self.reader.ok_or_else(|| CsvError::IllegalArgument("No reader set".to_string()))?;
        let encoding = encoding_rs::Encoding::for_label(self.charset.as_bytes()).unwrap_or(encoding_rs::UTF_8);
        let ext_reader = ExtendedBufferedReader::with_charset(reader, encoding);
        let lexer = Lexer::new(format.clone(), ext_reader);

        let character_offset = self.character_offset;
        let byte_offset = if self.byte_offset != 0 { self.byte_offset } else { self.character_offset };
        let record_number_start = self.record_number.saturating_sub(1);

        let mut parser = CSVParser {
            format,
            header_map: None,
            header_names: None,
            record_number: record_number_start,
            first_end_of_line: None,
            header_comment: None,
            trailer_comment: None,
            closed: false,
            lexer,
            record_list: Vec::new(),
            reusable_token: Token::new(),
            character_offset,
            byte_offset,
            track_bytes: self.track_bytes,
        };

        parser.initialize_headers()?;

        Ok(parser)
    }
}

impl Default for CSVParserBuilder {
    fn default() -> Self {
        CSVParserBuilder::new()
    }
}

/// CSV parser that reads records from an input reader.
/// Mirrors Java's CSVParser.
pub struct CSVParser {
    pub(crate) format: CSVFormat,
    pub(crate) header_map: Option<Arc<HashMap<String, usize>>>,
    pub(crate) header_names: Option<Arc<Vec<String>>>,
    pub(crate) record_number: u64,
    pub(crate) first_end_of_line: Option<String>,
    pub(crate) header_comment: Option<String>,
    pub(crate) trailer_comment: Option<String>,
    pub(crate) closed: bool,
    lexer: Lexer<Box<dyn io::Read>>,
    record_list: Vec<Option<String>>,
    reusable_token: Token,
    character_offset: u64,
    byte_offset: u64,
    track_bytes: bool,
}

impl CSVParser {
    /// Returns a new builder.
    pub fn builder() -> CSVParserBuilder {
        CSVParserBuilder::new()
    }

    /// Parses CSV from a string.
    pub fn parse_string(input: &str, format: CSVFormat) -> CsvResult<CSVParser> {
        CSVParserBuilder::new()
            .set_format(format)
            .set_reader(io::Cursor::new(input.as_bytes().to_vec()))
            .get()
    }

    fn is_strict_quote_mode(&self) -> bool {
        matches!(self.format.get_quote_mode(), Some(QuoteMode::AllNonNull) | Some(QuoteMode::NonNumeric))
    }

    fn handle_null(&self, input: String, is_quoted: bool) -> Option<String> {
        let null_string = self.format.get_null_string();
        let strict_quote_mode = self.is_strict_quote_mode();

        if let Some(ns) = null_string {
            if input == ns {
                // In strict quote mode, quoted nullString stays as string
                if strict_quote_mode && is_quoted {
                    return Some(input);
                }
                return None;
            }
        }
        // In strict quote mode with no nullString, empty unquoted → null
        if strict_quote_mode && null_string.is_none() && input.is_empty() && !is_quoted {
            return None;
        }
        Some(input)
    }

    fn add_record_value(&mut self, last_record: bool) {
        let input = if self.format.get_trim() {
            self.reusable_token.content.trim().to_string()
        } else {
            self.reusable_token.content.clone()
        };
        // Drop trailing empty field if trailing_delimiter is set and field is unquoted empty
        if last_record && input.is_empty() && self.format.get_trailing_delimiter() && !self.reusable_token.is_quoted {
            return;
        }
        let val = self.handle_null(input, self.reusable_token.is_quoted);
        self.record_list.push(val);
    }

    fn initialize_headers(&mut self) -> CsvResult<()> {
        // Java: if format.getHeader() != null (i.e., header was set, including empty array for "from first")
        let format_header_owned: Option<Vec<Option<String>>> = self.format.get_header().map(|h| h.to_vec());
        if format_header_owned.is_none() {
            return Ok(());
        }
        let format_header = format_header_owned.unwrap();

        let mut header_map: HashMap<String, usize> = HashMap::new();
        let mut header_names: Vec<String> = Vec::new();

        let header_record: Vec<Option<String>>;

        let skip_header = self.format.get_skip_header_record();
        if format_header.is_empty() {
            // Read header from first record - don't count it as a user record
            match self.next_record()? {
                None => return Ok(()),
                Some(rec) => {
                    self.header_comment = rec.comment.clone();
                    header_record = rec.values.clone();
                }
            }
            // Reset record number so first data record is #1
            self.record_number = 0;
        } else {
            if skip_header {
                // Skip first record, collect its comment, don't count it
                if let Some(rec) = self.next_record()? {
                    self.header_comment = rec.comment.clone();
                }
                // Reset record number so first data record is #1
                self.record_number = 0;
            }
            // Use explicit header
            header_record = format_header.iter().cloned().collect();
        }

        // Build name-to-index mapping
        let allow_missing = self.format.get_allow_missing_column_names();
        let dup_mode = self.format.get_duplicate_header_mode();
        let ignore_header_case = self.format.get_ignore_header_case();
        let mut observed_missing = false;

        for (i, hdr_opt) in header_record.iter().enumerate() {
            let header = hdr_opt.as_deref().unwrap_or("");
            let blank_header = header.trim().is_empty();

            if blank_header && !allow_missing {
                return Err(CsvError::IllegalArgument(format!(
                    "A header name is missing in [{}]",
                    header_record
                        .iter()
                        .map(|h| match h { None => "null".to_string(), Some(s) => s.clone() })
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }

            // For contains_header check, use case-insensitive if needed
            let contains_header = if blank_header {
                observed_missing
            } else if ignore_header_case {
                header_map.keys().any(|k: &String| k.eq_ignore_ascii_case(header))
            } else {
                header_map.contains_key(header)
            };

            let duplicates_allowed = dup_mode == DuplicateHeaderMode::AllowAll;
            let empty_duplicates_allowed = dup_mode == DuplicateHeaderMode::AllowEmpty;

            if contains_header && !duplicates_allowed && !(blank_header && empty_duplicates_allowed) {
                return Err(CsvError::IllegalArgument(format!(
                    "The header contains a duplicate name: \"{}\" in [{}]. If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                    header,
                    header_record
                        .iter()
                        .map(|h| match h { None => "null".to_string(), Some(s) => s.clone() })
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }

            observed_missing |= blank_header;

            if hdr_opt.is_some() {
                // Store original header name as key (Java TreeMap keeps original case)
                // For case-insensitive mode, the last occurrence wins (same as Java TreeMap behavior)
                header_map.insert(header.to_string(), i);
                header_names.push(header.to_string());
            }
        }

        self.header_map = Some(Arc::new(header_map));
        self.header_names = Some(Arc::new(header_names));

        Ok(())
    }

    /// Parses the next record from the current point in the stream.
    pub(crate) fn next_record(&mut self) -> CsvResult<Option<CSVRecord>> {
        self.record_list.clear();
        let mut sb: Option<String> = None;
        let start_char_position = self.lexer.get_character_position() + self.character_offset;
        let start_byte_position = if self.track_bytes {
            self.lexer.get_bytes_read() + self.byte_offset
        } else {
            0
        };

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;

            match self.reusable_token.token_type {
                TokenType::Token => {
                    self.add_record_value(false);
                }
                TokenType::Eorec => {
                    self.add_record_value(true);
                    break;
                }
                TokenType::Eof => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    } else if let Some(ref s) = sb {
                        self.trailer_comment = Some(s.clone());
                    }
                    break;
                }
                TokenType::Invalid => {
                    return Err(CsvError::UncheckedIo(format!(
                        "(line {}) invalid parse sequence",
                        self.lexer.get_current_line_number()
                    )));
                }
                TokenType::Comment => {
                    if sb.is_none() {
                        sb = Some(String::new());
                    }
                    if let Some(ref mut s) = sb {
                        if !s.is_empty() {
                            s.push('\n');
                        }
                        s.push_str(&self.reusable_token.content);
                    }
                    self.reusable_token.token_type = TokenType::Token; // read another
                }
            }

            if self.reusable_token.token_type != TokenType::Token {
                break;
            }
        }

        if !self.record_list.is_empty() {
            self.record_number += 1;

            let comment = sb;
            let header_map = self.header_map.clone();
            let header_names = self.header_names.clone();

            // Take the record_list instead of cloning it to avoid O(fields) allocations.
            // The next call to next_record() will clear self.record_list before reuse;
            // we pre-initialize it here so it's ready for the next record.
            let mut values = Vec::with_capacity(self.record_list.len());
            std::mem::swap(&mut values, &mut self.record_list);

            let record = CSVRecord {
                values,
                comment,
                record_number: self.record_number,
                character_position: start_char_position,
                byte_position: start_byte_position,
                header_map,
                header_names,
            };
            Ok(Some(record))
        } else {
            Ok(None)
        }
    }

    /// Returns all records as a Vec.
    pub fn get_records(&mut self) -> CsvResult<Vec<CSVRecord>> {
        let mut result = Vec::new();
        loop {
            match self.next_record()? {
                None => break,
                Some(r) => result.push(r),
            }
        }
        // Capture trailer comment from lexer's first EOL
        if self.first_end_of_line.is_none() {
            self.first_end_of_line = self.lexer.get_first_eol().map(|s| s.to_string());
        }
        Ok(result)
    }

    /// Returns the header map (column name → index), or None if no header.
    pub fn get_header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_deref()
    }

    /// Returns the header names list, or None if no header (empty list if header but no names).
    pub fn get_header_names(&self) -> Option<&[String]> {
        self.header_names.as_deref().map(|v| &**v)
    }

    /// Returns the first end-of-line sequence detected.
    pub fn get_first_end_of_line(&self) -> Option<&str> {
        // Prefer cached value, otherwise ask lexer
        self.first_end_of_line.as_deref()
            .or_else(|| self.lexer.get_first_eol())
    }

    /// Returns the header comment, if any.
    pub fn get_header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Returns the trailer comment, if any.
    pub fn get_trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Returns the current record number.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the current line number.
    pub fn get_current_line_number(&self) -> u64 {
        self.lexer.get_current_line_number()
    }

    /// Returns true if this parser has been closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Closes this parser.
    pub fn close(&mut self) {
        self.closed = true;
    }
}

/// Iterator over CSVRecord results from a CSVParser.
pub struct RecordIterator<'a> {
    parser: &'a mut CSVParser,
    finished: bool,
}

impl<'a> Iterator for RecordIterator<'a> {
    type Item = CsvResult<CSVRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished || self.parser.is_closed() {
            return None;
        }
        match self.parser.next_record() {
            Ok(Some(r)) => {
                // Update first_end_of_line from lexer if not set yet
                if self.parser.first_end_of_line.is_none() {
                    self.parser.first_end_of_line = self.parser.lexer.get_first_eol().map(|s| s.to_string());
                }
                Some(Ok(r))
            }
            Ok(None) => {
                self.finished = true;
                // Capture first_end_of_line
                if self.parser.first_end_of_line.is_none() {
                    self.parser.first_end_of_line = self.parser.lexer.get_first_eol().map(|s| s.to_string());
                }
                None
            }
            Err(e) => {
                self.finished = true;
                Some(Err(e))
            }
        }
    }
}

impl CSVParser {
    /// Returns an iterator over the records.
    pub fn records(&mut self) -> RecordIterator<'_> {
        RecordIterator {
            parser: self,
            finished: false,
        }
    }
}
