use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use crate::enums::{DuplicateHeaderMode, QuoteMode};
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::lexer::Lexer;
use crate::reader::ExtendedBufferedReader;
use crate::record::CsvRecord;
use crate::token::{Token, TokenType};

/// CSV parser. Wraps a Lexer and assembles CsvRecords.
pub struct CsvParser {
    lexer: Lexer,
    format: CsvFormat,
    /// Shared header map for all records (None if no header configured).
    header_map: Option<Arc<HashMap<String, usize>>>,
    /// Ordered list of header names.
    header_names: Vec<String>,
    /// Comment encountered before/with the header row.
    header_comment: Option<String>,
    /// Comment after last record (set at EOF).
    trailer_comment: Option<String>,
    /// Monotonically incrementing record counter.
    record_number: u64,
    /// Reusable token to avoid allocations.
    reusable_token: Token,
    /// Reusable record field accumulator.
    record_list: Vec<Option<String>>,
}

impl CsvParser {
    /// Construct a parser from a format and a reader.
    pub fn new<R: Read + 'static>(format: CsvFormat, reader: R) -> Result<Self, CsvError> {
        let ebr = ExtendedBufferedReader::new(Box::new(reader));
        let lexer = Lexer::new(format.clone(), ebr);
        let mut parser = CsvParser {
            lexer,
            format,
            header_map: None,
            header_names: Vec::new(),
            header_comment: None,
            trailer_comment: None,
            record_number: 0,
            reusable_token: Token::new(),
            record_list: Vec::new(),
        };
        parser.create_headers()?;
        Ok(parser)
    }

    // -------------------------------------------------------------------------
    // Header construction
    // -------------------------------------------------------------------------

    fn create_headers(&mut self) -> Result<(), CsvError> {
        let format_headers = match &self.format.headers {
            None => return Ok(()), // no header configured
            Some(h) => h.clone(),
        };

        let header_record: Option<Vec<String>>;

        if format_headers.is_empty() {
            // Read first record as header
            let rec = self.next_record_internal()?;
            match rec {
                None => {
                    header_record = None;
                }
                Some(r) => {
                    self.header_comment = r.comment().map(str::to_owned);
                    header_record = Some(r.values().iter().map(|v| {
                        v.as_deref().unwrap_or("").to_owned()
                    }).collect());
                }
            }
        } else {
            if self.format.skip_header_record {
                let rec = self.next_record_internal()?;
                if let Some(r) = rec {
                    self.header_comment = r.comment().map(str::to_owned);
                }
            }
            header_record = Some(format_headers);
        }

        let hdr = match header_record {
            None => return Ok(()),
            Some(h) => h,
        };

        // Build name->index map
        let ignore_case = self.format.ignore_header_case;
        let dup_mode = self.format.duplicate_header_mode;

        let mut map: HashMap<String, usize> = HashMap::new();
        let mut names: Vec<String> = Vec::with_capacity(hdr.len());
        let mut observed_missing = false;

        for (i, header) in hdr.iter().enumerate() {
            let blank = is_blank(header);
            if blank && !self.format.allow_missing_column_names {
                return Err(CsvError::new(format!(
                    "A header name is missing in {:?}", hdr
                )));
            }

            let key = if ignore_case { header.to_lowercase() } else { header.clone() };
            let contains = if blank { observed_missing } else { map.contains_key(&key) };

            let dups_allowed = dup_mode == DuplicateHeaderMode::ALLOW_ALL;
            let empty_dups_allowed = dup_mode == DuplicateHeaderMode::ALLOW_EMPTY;

            if contains && !dups_allowed && !(blank && empty_dups_allowed) {
                return Err(CsvError::new(format!(
                    "The header contains a duplicate name: \"{}\" in {:?}. If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                    header, hdr
                )));
            }

            observed_missing |= blank;

            // null headers (None) are skipped in name list but still occupy an index
            // In our case we represent null as empty string placeholder
            map.insert(key, i);
            names.push(header.clone());
        }

        self.header_map = Some(Arc::new(map));
        self.header_names = names;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Field helpers
    // -------------------------------------------------------------------------

    fn handle_null(&self, input: String) -> Option<String> {
        let is_quoted = self.reusable_token.is_quoted;
        let strict_quote_mode = self.is_strict_quote_mode();

        if let Some(ref ns) = self.format.null_string {
            if &input == ns {
                // nullString match: null unless strict quote mode and it was quoted
                return if strict_quote_mode && is_quoted { Some(input) } else { None };
            }
        } else if strict_quote_mode && input.is_empty() && !is_quoted {
            return None;
        }

        Some(input)
    }

    fn is_strict_quote_mode(&self) -> bool {
        matches!(self.format.quote_mode,
            Some(QuoteMode::ALL_NON_NULL) | Some(QuoteMode::NON_NUMERIC))
    }

    fn add_record_value(&mut self, last_record: bool) {
        let raw = std::mem::take(&mut self.reusable_token.content);
        let input = if self.format.trim {
            let trimmed_len = raw.trim().len();
            if trimmed_len == raw.len() {
                raw
            } else {
                raw.trim().to_owned()
            }
        } else {
            raw
        };
        // Drop empty trailing field produced by trailing delimiter (only if not quoted)
        if last_record
            && input.is_empty()
            && self.format.trailing_delimiter
            && !self.reusable_token.is_quoted
        {
            return;
        }
        let value = self.handle_null(input);
        self.record_list.push(value);
    }

    // -------------------------------------------------------------------------
    // Internal record reading
    // -------------------------------------------------------------------------

    /// Read the next record without updating record_number (used for header reading).
    fn next_record_internal(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        self.record_list.clear();
        let mut comment_buf: Option<String> = None;
        let start_char_pos = self.lexer.character_position();

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;

            match self.reusable_token.ttype {
                TokenType::Token => {
                    self.add_record_value(false);
                }
                TokenType::EoRecord => {
                    self.add_record_value(true);
                    break;
                }
                TokenType::Eof => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    } else if let Some(c) = comment_buf.take() {
                        self.trailer_comment = Some(c);
                    }
                    break;
                }
                TokenType::Invalid => {
                    return Err(CsvError::new(format!(
                        "(line {}) invalid parse sequence",
                        self.lexer.line_number()
                    )));
                }
                TokenType::Comment => {
                    let content = std::mem::take(&mut self.reusable_token.content);
                    match &mut comment_buf {
                        None => comment_buf = Some(content),
                        Some(buf) => {
                            buf.push('\n');
                            buf.push_str(&content);
                        }
                    }
                    // Treat as TOKEN to keep looping
                    self.reusable_token.ttype = TokenType::Token;
                }
            }

            if self.reusable_token.ttype != TokenType::Token {
                break;
            }
        }

        if self.record_list.is_empty() {
            return Ok(None);
        }

        let rec = CsvRecord::new(
            self.record_list.drain(..).collect(),
            comment_buf,
            0, // placeholder record number (headers don't count)
            start_char_pos,
            self.header_map.clone(),
        );
        Ok(Some(rec))
    }

    // -------------------------------------------------------------------------
    // Public API
    // -------------------------------------------------------------------------

    /// Read the next record, returning None at EOF.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        self.record_list.clear();
        let mut comment_buf: Option<String> = None;
        let start_char_pos = self.lexer.character_position();

        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;

            match self.reusable_token.ttype {
                TokenType::Token => {
                    self.add_record_value(false);
                }
                TokenType::EoRecord => {
                    self.add_record_value(true);
                    break;
                }
                TokenType::Eof => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    } else if let Some(c) = comment_buf.take() {
                        self.trailer_comment = Some(c);
                    }
                    break;
                }
                TokenType::Invalid => {
                    return Err(CsvError::new(format!(
                        "(line {}) invalid parse sequence",
                        self.lexer.line_number()
                    )));
                }
                TokenType::Comment => {
                    let content = std::mem::take(&mut self.reusable_token.content);
                    match &mut comment_buf {
                        None => comment_buf = Some(content),
                        Some(buf) => {
                            buf.push('\n');
                            buf.push_str(&content);
                        }
                    }
                    // Treat as TOKEN to keep reading
                    self.reusable_token.ttype = TokenType::Token;
                }
            }

            if self.reusable_token.ttype != TokenType::Token {
                break;
            }
        }

        if self.record_list.is_empty() {
            return Ok(None);
        }

        self.record_number += 1;
        let rec = CsvRecord::new(
            self.record_list.drain(..).collect(),
            comment_buf,
            self.record_number,
            start_char_pos,
            self.header_map.clone(),
        );
        Ok(Some(rec))
    }

    /// Return record number of last emitted record.
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Return current line number.
    pub fn current_line_number(&self) -> u64 {
        self.lexer.line_number()
    }

    /// Return the header map.
    pub fn header_map(&self) -> Option<&Arc<HashMap<String, usize>>> {
        self.header_map.as_ref()
    }

    /// Return ordered header names.
    pub fn header_names(&self) -> &[String] {
        &self.header_names
    }

    /// Return comment seen before/with the header record.
    pub fn header_comment(&self) -> Option<&str> {
        self.header_comment.as_deref()
    }

    /// Return comment after last record (only available after EOF).
    pub fn trailer_comment(&self) -> Option<&str> {
        self.trailer_comment.as_deref()
    }

    /// Return the first end-of-line string encountered.
    pub fn first_end_of_line(&self) -> Option<&str> {
        self.lexer.first_eol()
    }
}

fn is_blank(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii_whitespace())
}

impl Iterator for CsvParser {
    type Item = Result<CsvRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.next_record() {
            Ok(Some(r)) => Some(Ok(r)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}
