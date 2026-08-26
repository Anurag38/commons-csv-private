use std::collections::HashMap;
use std::rc::Rc;
use crate::{CsvFormat, CsvRecord, CsvError, Token, TokenType, QuoteMode, DuplicateHeaderMode};
use crate::{ExtendedBufferedReader};
use crate::reader;
use crate::lexer;
use crate::token;
use crate::Lexer;

pub struct CsvParser {
    pub(crate) format: CsvFormat,
    pub(crate) lexer: Lexer,
    pub(crate) header_names: Option<Vec<String>>,
    pub(crate) header_map: Option<Rc<HashMap<String, usize>>>,
    pub(crate) first_end_of_line: Option<String>,
    pub(crate) header_comment: Option<String>,
    pub(crate) trailer_comment: Option<String>,
    // keep for scaffold compat (unused at runtime)
    pub(crate) input: String,
    record_number: i64,
    token: Token,
    record_list: Vec<Option<String>>,
}

pub fn parse_str(input: &str, format: &CsvFormat) -> Result<CsvParser, CsvError> {
    let reader = reader::new(input);
    let lex = lexer::new(format, reader);
    let mut parser = CsvParser {
        format: format.clone(),
        lexer: lex,
        header_names: None,
        header_map: None,
        first_end_of_line: None,
        header_comment: None,
        trailer_comment: None,
        input: input.to_string(),
        record_number: 0,
        token: token::new(),
        record_list: Vec::new(),
    };
    parser.create_headers()?;
    // In Java, recordNumber is assigned AFTER createHeaders(), resetting the counter.
    // This means header records consumed during init don't count toward data record numbers.
    parser.record_number = 0;
    Ok(parser)
}

impl CsvParser {
    /// Returns true if the format's QuoteMode is ALL_NON_NULL or NON_NUMERIC.
    fn is_strict_quote_mode(&self) -> bool {
        matches!(self.format.quote_mode(), Some(QuoteMode::AllNonNull) | Some(QuoteMode::NonNumeric))
    }

    /// Handles whether an input string should be treated as null.
    /// token_is_quoted: whether the last token was quoted.
    fn handle_null(&self, input: &str, token_is_quoted: bool) -> Option<String> {
        let null_string = self.format.null_string();
        let strict = self.is_strict_quote_mode();
        if let Some(ns) = null_string {
            if input == ns {
                // In strict mode, a quoted value matching nullString stays as-is
                if strict && token_is_quoted {
                    return Some(input.to_string());
                }
                return None;
            }
        } else {
            // null_string is None: in strict mode, unquoted empty → null
            if strict && input.is_empty() && !token_is_quoted {
                return None;
            }
        }
        Some(input.to_string())
    }

    fn add_record_value(&mut self, last_record: bool) {
        let raw = self.token.content.clone();
        let input = if self.format.trim() {
            raw.trim().to_string()
        } else {
            raw
        };
        // Drop trailing delimiter empty field (unquoted only)
        if last_record && input.is_empty() && self.format.trailing_delimiter() && !self.token.is_quoted {
            return;
        }
        let is_quoted = self.token.is_quoted;
        let value = self.handle_null(&input, is_quoted);
        self.record_list.push(value);
    }

    /// Initialise headers from the format. Called once at construction.
    fn create_headers(&mut self) -> Result<(), CsvError> {
        let format_header = match self.format.header() {
            None => return Ok(()),
            Some(h) => h.clone(),
        };

        // Build header_map, possibly case-insensitive
        let ignore_case = self.format.ignore_header_case();
        let allow_missing = self.format.allow_missing_column_names();
        let dup_mode = self.format.duplicate_header_mode().clone();

        // Determine the actual header record
        let header_record: Vec<String>;
        if format_header.is_empty() {
            // Read header from first line
            match self.next_record()? {
                None => {
                    // Empty input with no records - set empty headers
                    self.header_names = Some(Vec::new());
                    self.header_map = Some(Rc::new(HashMap::new()));
                    return Ok(());
                }
                Some(rec) => {
                    self.header_comment = rec.comment.clone();
                    header_record = rec.values.into_iter()
                        .map(|v| v.unwrap_or_default())
                        .collect();
                }
            }
        } else {
            if self.format.skip_header_record() {
                if let Some(rec) = self.next_record()? {
                    self.header_comment = rec.comment.clone();
                }
            }
            header_record = format_header;
        }

        // Build name→index map
        let mut raw_map: Vec<(String, usize)> = Vec::new();
        let mut observed_missing = false;
        let mut names: Vec<String> = Vec::new();

        for (i, header) in header_record.iter().enumerate() {
            let blank = header.trim().is_empty();
            if blank && !allow_missing {
                return Err(CsvError::IllegalArgument(format!(
                    "A header name is missing in {:?}", header_record
                )));
            }

            // Check for duplicate
            let lookup_key = if ignore_case { header.to_lowercase() } else { header.clone() };
            let contains = if blank {
                observed_missing
            } else {
                raw_map.iter().any(|(k, _)| {
                    if ignore_case { k.to_lowercase() == lookup_key } else { k == header }
                })
            };

            let dup_all = dup_mode == DuplicateHeaderMode::AllowAll;
            let dup_empty = dup_mode == DuplicateHeaderMode::AllowEmpty;

            if contains && !dup_all && !(blank && dup_empty) {
                return Err(CsvError::IllegalArgument(format!(
                    "The header contains a duplicate name: \"{}\" in {:?}. If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                    header, header_record
                )));
            }

            observed_missing |= blank;

            // Only add non-null headers (in Java: if header != null; here we add non-empty after allowing missing)
            // Java adds ALL headers including blank if header != null (null only happens from null array element)
            // In Rust, we always have a String (never null), so we add all
            raw_map.push((header.clone(), i));
            names.push(header.clone());
        }

        // Build the final HashMap (original-case keys; case-insensitive lookup is
        // handled by the caller when ignore_header_case is set)
        let mut map: HashMap<String, usize> = HashMap::new();

        // Insert with original-case keys. Java's TreeMap(CASE_INSENSITIVE_ORDER)
        // stores keys as-is but looks up case-insensitively. We store original case.
        // Java: headerMap.put(header, i) - always overwrites, keeping last occurrence.
        for (name, idx) in raw_map {
            map.insert(name, idx);
        }

        self.header_names = Some(names);
        self.header_map = Some(Rc::new(map));
        Ok(())
    }

    /// Parse the next record. Returns None at EOF.
    pub(crate) fn next_record(&mut self) -> Result<Option<CsvRecord>, CsvError> {
        self.record_list.clear();
        let mut comment_buf: Option<String> = None;

        loop {
            self.token.reset();
            self.lexer.next_token(&mut self.token)?;

            match self.token.ttype.clone() {
                TokenType::Token => {
                    self.add_record_value(false);
                    // continue loop
                }
                TokenType::EoRecord => {
                    self.add_record_value(true);
                    break;
                }
                TokenType::Eof => {
                    if self.token.is_ready {
                        self.add_record_value(true);
                    } else if let Some(cb) = comment_buf.take() {
                        self.trailer_comment = Some(cb);
                    }
                    break;
                }
                TokenType::Invalid => {
                    return Err(CsvError::Csv(format!(
                        "(line {}) invalid parse sequence",
                        self.lexer.get_current_line_number()
                    )));
                }
                TokenType::Comment => {
                    match comment_buf {
                        None => {
                            comment_buf = Some(self.token.content.clone());
                        }
                        Some(ref mut cb) => {
                            cb.push('\n');
                            cb.push_str(&self.token.content);
                        }
                    }
                    // Force continue: treat comment as TOKEN type (read another token)
                    // Already handled by the loop - we just continue
                }
            }

            // Continue if we need more tokens (TOKEN type continues the loop,
            // Comment type also continues)
            if self.token.ttype != TokenType::Token && self.token.ttype != TokenType::Comment {
                break;
            }
        }

        if self.record_list.is_empty() {
            // Update first_end_of_line from lexer
            if self.first_end_of_line.is_none() {
                self.first_end_of_line = self.lexer.get_first_eol();
            }
            return Ok(None);
        }

        self.record_number += 1;
        // Update first_end_of_line from lexer
        if self.first_end_of_line.is_none() {
            self.first_end_of_line = self.lexer.get_first_eol();
        }

        let values = std::mem::take(&mut self.record_list);
        let hmap = self.header_map.clone();
        let record = CsvRecord {
            values,
            comment: comment_buf,
            record_number: self.record_number,
            header_map: hmap,
        };
        Ok(Some(record))
    }

    pub fn records(&mut self) -> Result<Vec<CsvRecord>, CsvError> {
        let mut result = Vec::new();
        let max_rows = self.format.max_rows();
        loop {
            if max_rows > 0 && result.len() as i64 >= max_rows {
                break;
            }
            match self.next_record()? {
                None => break,
                Some(rec) => result.push(rec),
            }
        }
        Ok(result)
    }

    pub fn header_names(&self) -> Option<Vec<String>> {
        self.header_names.clone()
    }

    pub fn header_map(&self) -> Option<Rc<HashMap<String, usize>>> {
        self.header_map.clone()
    }

    pub fn get_first_end_of_line(&self) -> Option<String> {
        // Try cached value first, then from lexer
        if self.first_end_of_line.is_some() {
            return self.first_end_of_line.clone();
        }
        self.lexer.get_first_eol()
    }

    pub fn get_header_comment(&self) -> Option<String> {
        self.header_comment.clone()
    }

    pub fn get_trailer_comment(&self) -> Option<String> {
        self.trailer_comment.clone()
    }
}
