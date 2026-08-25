use std::collections::HashMap;
use std::io::Read;
use std::rc::Rc;
use crate::error::{CsvError, Result};
use crate::format::CsvFormat;
use crate::lexer::Lexer;
use crate::quote_mode::QuoteMode;
use crate::reader::ExtendedBufferedReader;
use crate::record::CsvRecord;
use crate::token::{Token, TokenType};
use crate::duplicate_header_mode::DuplicateHeaderMode;

/// CSV parser. Analog of Java's CSVParser.
pub struct CsvParser<R: Read> {
    lexer: Lexer<R>,
    format: CsvFormat,
    header_map: Option<Rc<HashMap<String, usize>>>,
    header_names: Vec<String>,
    record_number: u64,
    /// Reusable token buffer.
    reuse_token: Token,
    /// Whether the parser has been started (header read, etc.).
    started: bool,
    /// Pending comment to attach to the next record.
    pending_comment: Option<String>,
}

impl<R: Read> CsvParser<R> {
    /// Creates a new parser reading from the given reader.
    pub fn new(reader: R, format: CsvFormat) -> Result<Self> {
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = Lexer::new(format.clone(), ebr);
        Ok(CsvParser {
            lexer,
            format,
            header_map: None,
            header_names: vec![],
            record_number: 0,
            reuse_token: Token::new(),
            started: false,
            pending_comment: None,
        })
    }

    /// Returns the format used by this parser.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    /// Returns the header map (column name → index), if headers were set.
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_deref()
    }

    /// Returns the header names, in order.
    pub fn header_names(&self) -> &[String] {
        &self.header_names
    }

    /// Returns the number of records parsed so far.
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the current line number in the source.
    pub fn current_line_number(&self) -> u64 {
        self.lexer.current_line_number()
    }

    /// Returns the character position of the current record.
    pub fn character_position(&self) -> u64 {
        self.lexer.character_position()
    }

    /// Parses and returns the next record, or None at EOF.
    pub fn next_record(&mut self) -> Result<Option<CsvRecord>> {
        // Initialize headers on first call
        if !self.started {
            self.started = true;
            self.initialize_headers()?;
        }

        loop {
            // Check max_rows limit (0 means unlimited)
            let max_rows = self.format.max_rows();
            if max_rows > 0 && self.record_number >= max_rows as u64 {
                return Ok(None);
            }

            match self.read_one_record()? {
                None => return Ok(None),
                Some(rec) => {
                    // Skip empty records if ignoreEmptyLines
                    if self.format.is_ignore_empty_lines() && is_empty_record(&rec) {
                        // Undo the record_number increment
                        self.record_number -= 1;
                        continue;
                    }
                    return Ok(Some(rec));
                }
            }
        }
    }

    /// Reads a single record from the lexer. Returns None at EOF (with no content).
    /// Comments are stored as pending_comment to be attached to the next real record.
    fn read_one_record(&mut self) -> Result<Option<CsvRecord>> {
        let char_pos = self.lexer.character_position();
        let null_string = self.format.null_string().map(|s| s.to_owned());
        let do_trim = self.format.is_trim();
        let quote_mode = self.format.quote_mode();
        let mut values: Vec<Option<String>> = Vec::new();
        let mut last_quoted = false;
        let mut done = false;

        while !done {
            self.reuse_token.reset();
            self.lexer.next_token(&mut self.reuse_token)?;

            match self.reuse_token.token_type {
                TokenType::Token => {
                    let val = process_value(&self.reuse_token.content, &null_string, self.reuse_token.is_quoted, do_trim, quote_mode);
                    last_quoted = self.reuse_token.is_quoted;
                    values.push(val);
                }
                TokenType::EoRecord => {
                    let val = process_value(&self.reuse_token.content, &null_string, self.reuse_token.is_quoted, do_trim, quote_mode);
                    last_quoted = self.reuse_token.is_quoted;
                    values.push(val);
                    done = true;
                }
                TokenType::Eof => {
                    if self.reuse_token.is_ready {
                        let val = process_value(&self.reuse_token.content, &null_string, self.reuse_token.is_quoted, do_trim, quote_mode);
                        last_quoted = self.reuse_token.is_quoted;
                        values.push(val);
                    }
                    done = true;
                }
                TokenType::Comment => {
                    // Save comment and continue to read the next line's values
                    self.pending_comment = Some(self.reuse_token.content.clone());
                    done = true;
                    let comment = self.pending_comment.take();
                    // Loop: read the actual data record and attach comment to it
                    return self.read_record_with_comment(comment, null_string, do_trim, quote_mode);
                }
                TokenType::Invalid => {
                    done = true;
                }
            }
        }

        // Handle trailing_delimiter: drop last unquoted empty field if trailing delimiter is configured
        if self.format.is_trailing_delimiter() && !values.is_empty() && !last_quoted {
            if let Some(last) = values.last() {
                if last.as_deref() == Some("") || last.is_none() {
                    values.pop();
                }
            }
        }

        if values.is_empty() {
            return Ok(None);
        }

        let comment = self.pending_comment.take();
        self.record_number += 1;
        let rec = CsvRecord::new(
            values,
            self.header_map.clone(),
            comment,
            self.record_number,
            char_pos,
        );
        Ok(Some(rec))
    }

    /// Reads a record and attaches the given comment to it.
    fn read_record_with_comment(
        &mut self,
        comment: Option<String>,
        null_string: Option<String>,
        do_trim: bool,
        quote_mode: Option<QuoteMode>,
    ) -> Result<Option<CsvRecord>> {
        let char_pos = self.lexer.character_position();
        let mut values: Vec<Option<String>> = Vec::new();
        let mut done = false;

        while !done {
            self.reuse_token.reset();
            self.lexer.next_token(&mut self.reuse_token)?;

            match self.reuse_token.token_type {
                TokenType::Token => {
                    let val = process_value(&self.reuse_token.content, &null_string, self.reuse_token.is_quoted, do_trim, quote_mode);
                    values.push(val);
                }
                TokenType::EoRecord => {
                    let val = process_value(&self.reuse_token.content, &null_string, self.reuse_token.is_quoted, do_trim, quote_mode);
                    values.push(val);
                    done = true;
                }
                TokenType::Eof => {
                    if self.reuse_token.is_ready {
                        let val = process_value(&self.reuse_token.content, &null_string, self.reuse_token.is_quoted, do_trim, quote_mode);
                        values.push(val);
                    }
                    done = true;
                }
                TokenType::Comment => {
                    // Another comment - save it as pending
                    self.pending_comment = Some(self.reuse_token.content.clone());
                    done = true;
                }
                TokenType::Invalid => {
                    done = true;
                }
            }
        }

        // Handle trailing_delimiter: drop last empty field if trailing delimiter is configured
        if self.format.is_trailing_delimiter() && !values.is_empty() {
            if let Some(last) = values.last() {
                if last.as_deref() == Some("") || last.is_none() {
                    values.pop();
                }
            }
        }

        if values.is_empty() {
            return Ok(None);
        }

        self.record_number += 1;
        let rec = CsvRecord::new(
            values,
            self.header_map.clone(),
            comment,
            self.record_number,
            char_pos,
        );
        Ok(Some(rec))
    }

    /// Initialize headers if configured.
    fn initialize_headers(&mut self) -> Result<()> {
        match self.format.headers() {
            None => {
                // No headers configured
            }
            Some(hdrs) if hdrs.is_empty() => {
                // Parse headers from first record
                if let Some(rec) = self.read_one_record()? {
                    let names: Vec<String> = rec.values().iter()
                        .map(|v| v.clone().unwrap_or_default())
                        .collect();
                    validate_headers(&names, self.format.duplicate_header_mode(), self.format.is_allow_missing_column_names())?;
                    let map = build_header_map(&names);
                    self.header_names = names;
                    self.header_map = Some(Rc::new(map));
                    // Reset record_number: headers don't count as user-visible records
                    self.record_number = 0;
                }
            }
            Some(hdrs) => {
                // Explicit headers
                let names = hdrs.to_vec();
                let map = build_header_map(&names);
                self.header_names = names;
                self.header_map = Some(Rc::new(map));
                // Skip header record in data if configured
                if self.format.is_skip_header_record() {
                    self.read_one_record()?;
                    // Reset record_number: skipped header doesn't count
                    self.record_number = 0;
                }
            }
        }
        Ok(())
    }

    /// Parses all remaining records into a Vec.
    pub fn records(mut self) -> Result<Vec<CsvRecord>> {
        let mut result = Vec::new();
        while let Some(rec) = self.next_record()? {
            result.push(rec);
        }
        Ok(result)
    }

    /// Closes the parser and its underlying reader.
    pub fn close(&mut self) -> Result<()> {
        self.lexer.close()
    }
}

fn process_value(content: &str, null_string: &Option<String>, is_quoted: bool, do_trim: bool, quote_mode: Option<QuoteMode>) -> Option<String> {
    // With ALL_NON_NULL or NON_NUMERIC quote mode, quoted values are never null
    let strict_mode = quote_mode == Some(QuoteMode::AllNonNull) || quote_mode == Some(QuoteMode::NonNumeric);
    let quoted_preserves = is_quoted && strict_mode;

    if !quoted_preserves {
        if let Some(ns) = null_string {
            if content == ns.as_str() {
                return None;
            }
        }
        // With strict modes (ALL_NON_NULL, NON_NUMERIC), unquoted empty = null
        if strict_mode && !is_quoted && content.is_empty() {
            return None;
        }
    }
    let s = if do_trim { content.trim().to_owned() } else { content.to_owned() };
    Some(s)
}

fn is_empty_record(rec: &CsvRecord) -> bool {
    rec.values().len() == 1
        && rec.values()[0].as_deref().unwrap_or("").is_empty()
        && rec.comment().is_none()
}

fn build_header_map(names: &[String]) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (i, name) in names.iter().enumerate() {
        map.entry(name.clone()).or_insert(i);
    }
    map
}

fn validate_headers(names: &[String], dup_mode: DuplicateHeaderMode, allow_missing: bool) -> Result<()> {
    use std::collections::HashSet;
    // Check for missing (empty) column names
    if !allow_missing {
        for name in names {
            if name.trim().is_empty() {
                return Err(CsvError::Validation(format!(
                    "A header name is missing in {:?}", names
                )));
            }
        }
    }
    // Check for duplicate headers based on mode
    if dup_mode != DuplicateHeaderMode::AllowAll {
        let empty_dups_allowed = dup_mode == DuplicateHeaderMode::AllowEmpty;
        let mut seen: HashSet<String> = HashSet::new();
        for name in names {
            let blank = name.trim().is_empty();
            let key = if blank { "".to_string() } else { name.clone() };
            let was_present = !seen.insert(key);
            if was_present && !(blank && empty_dups_allowed) {
                return Err(CsvError::Validation(format!(
                    "The header contains a duplicate name: \"{}\" in {:?}", name, names
                )));
            }
        }
    }
    Ok(())
}

/// Iterator over CSV records.
pub struct CsvParserIter<R: Read> {
    parser: CsvParser<R>,
}

impl<R: Read> Iterator for CsvParserIter<R> {
    type Item = Result<CsvRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.parser.next_record() {
            Ok(Some(rec)) => Some(Ok(rec)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

impl<R: Read> IntoIterator for CsvParser<R> {
    type Item = Result<CsvRecord>;
    type IntoIter = CsvParserIter<R>;

    fn into_iter(self) -> Self::IntoIter {
        CsvParserIter { parser: self }
    }
}
