use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use crate::error::CsvError;
use crate::format::CSVFormat;
use crate::record::{CSVMutableRecord, CSVRecord};
use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};

/// Parses CSV files according to the specified `CSVFormat`.
pub struct CSVParser<R: Read> {
    lexer: crate::lexer::Lexer<R>,
    format: CSVFormat,
    header_map: Option<Arc<HashMap<String, usize>>>,
    /// 1-based record number of the last record returned (i64 to mirror Java's signed long).
    record_number: i64,
    /// Character offset at the start of the parser (used for CSVRecord.character_position).
    character_offset: u64,
    /// True once the parser is closed.
    closed: bool,
    /// Pending comment to attach to the next data record.
    pending_comment: Option<String>,
    /// Reusable token buffer.
    reusable_token: Token,
    /// Values list for building records (None = field matched nullString).
    record_list: Vec<Option<String>>,
}

impl<R: Read> CSVParser<R> {
    /// Creates a new parser for the given reader and format, starting at offset 0 / record 1.
    /// Java default constructor: `this(reader, format, 0, 1)` — first record number is 1.
    pub fn new(reader: R, format: CSVFormat) -> Result<Self, CsvError> {
        Self::new_with_offsets(reader, format, 0, 1)
    }

    /// Creates a new parser for the given reader and format with explicit offsets.
    /// `character_offset` is the byte offset in the underlying stream where this parser starts.
    /// `record_number` is the 0-based record number to start from.
    pub fn new_with_offsets(
        reader: R,
        format: CSVFormat,
        character_offset: u64,
        record_number: u64,
    ) -> Result<Self, CsvError> {
        let ebr = ExtendedBufferedReader::new(reader);
        let lexer = crate::lexer::Lexer::new(format.clone(), ebr);
        // Java: initializeHeader() is called first (may call nextRecord()),
        // THEN this.recordNumber = recordNumber - 1  (so recordNumber=1 → stored as 0).
        // nextRecord() does recordNumber++ before returning.
        // With default recordNumber=1: stored=0, first nextRecord() → 1. ✓
        let initial_record_number = (record_number as i64).wrapping_sub(1);
        let mut parser = CSVParser {
            lexer,
            format,
            header_map: None,
            record_number: initial_record_number,
            character_offset,
            closed: false,
            pending_comment: None,
            reusable_token: Token::new(),
            record_list: Vec::new(),
        };
        parser.header_map = parser.initialize_header()?;
        // Java resets recordNumber AFTER initializeHeader() (which may have incremented it).
        // This ensures header consumption doesn't affect user-visible record numbering.
        parser.record_number = initial_record_number;
        Ok(parser)
    }

    /// Parse from a `std::io::Read`.
    pub fn parse(reader: R, format: CSVFormat) -> Result<Self, CsvError> {
        Self::new(reader, format)
    }

    /// Returns the current (1-based) line number in the stream.
    pub fn current_line_number(&self) -> u64 {
        self.lexer.current_line_number()
    }

    /// Returns the first EOL sequence seen in the stream.
    pub fn first_end_of_line(&self) -> Option<&str> {
        self.lexer.first_eol()
    }

    /// Returns the shared header map (column name -> 0-based index), if any.
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_deref()
    }

    /// Returns the 1-based record number of the last record returned.
    pub fn record_number(&self) -> i64 {
        self.record_number
    }

    /// Collects all remaining records into a Vec.
    pub fn get_records(&mut self) -> Result<Vec<CSVRecord>, CsvError> {
        let mut records = Vec::new();
        while let Some(record) = self.next_record()? {
            records.push(record);
        }
        Ok(records)
    }

    /// Returns whether this parser has been closed.
    pub fn is_closed(&self) -> bool {
        self.closed || self.lexer.is_closed()
    }

    /// Closes the underlying reader.
    pub fn close(&mut self) -> Result<(), CsvError> {
        if !self.closed {
            self.lexer.close()?;
            self.closed = true;
        }
        Ok(())
    }

    /// Reads the next CSV record. Returns `None` at EOF.
    pub fn next_record(&mut self) -> Result<Option<CSVRecord>, CsvError> {
        self.record_list.clear();
        let mut sb: Option<String> = None;
        let start_char_pos = self.lexer.character_position() + self.character_offset;
        loop {
            self.reusable_token.reset();
            self.lexer.next_token(&mut self.reusable_token)?;

            match self.reusable_token.token_type {
                TokenType::Invalid => {
                    self.closed = true;
                    return Err(CsvError::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!(
                            "(line {}) invalid parse sequence",
                            self.current_line_number()
                        ),
                    )));
                }
                TokenType::Token => {
                    self.add_record_value(false);
                }
                TokenType::EoRecord => {
                    // Java calls addRecordValue(true) for EORECORD so trailing-delimiter logic fires
                    self.add_record_value(true);
                    break;
                }
                TokenType::Eof => {
                    if self.reusable_token.is_ready {
                        self.add_record_value(true);
                    }
                    break;
                }
                TokenType::Comment => {
                    // accumulate comment lines; move content out to avoid clone
                    let comment_line = std::mem::take(&mut self.reusable_token.content);
                    match sb {
                        None => sb = Some(comment_line),
                        Some(ref mut s) => {
                            s.push('\n');
                            s.push_str(&comment_line);
                        }
                    }
                    // continue looping — comment tokens do not break the record loop
                }
            }
        }

        // Attach accumulated comment:
        // Java: if record is empty (pure comment block with no data), returns null from nextRecord.
        // The comment attaches to the NEXT record via pending_comment.
        // If we have data in this record, the comment precedes this record's data, so attach it now.
        if let Some(comment_text) = sb {
            if self.record_list.is_empty() {
                // pure-comment block, no data record — stash for next data record
                self.pending_comment = Some(comment_text);
            } else {
                // comment immediately precedes this record's data — attach directly
                // (overwrite any previously stashed pending comment; matches Java behavior
                //  where comments flow to the immediately following record)
                self.pending_comment = Some(comment_text);
            }
        }

        if self.record_list.is_empty() {
            return Ok(None);
        }

        self.record_number = self.record_number.wrapping_add(1);

        // Determine comment to attach: pending_comment was set above (or carried from prior call)
        let comment = self.pending_comment.take();

        // Pass record_list values directly (preserving Option<String> for nullString support)
        let values: Vec<Option<String>> = std::mem::take(&mut self.record_list);

        let record = if self.format.is_mutable_records() {
            let r = CSVMutableRecord::new(
                values,
                self.header_map.clone(),
                comment,
                self.record_number,
                start_char_pos as i64,
            );
            r.immutable()
        } else {
            CSVRecord::new(
                values,
                self.header_map.clone(),
                comment,
                self.record_number,
                start_char_pos as i64,
            )
        };

        Ok(Some(record))
    }

    /// Converts this parser into an iterator of Results.
    pub fn into_iter(self) -> CSVParserIter<R> {
        CSVParserIter {
            parser: self,
            done: false,
        }
    }

    // ── private helpers ───────────────────────────────────────────────────────

    /// Adds the current token value to `record_list`, applying trim/nullString rules.
    fn add_record_value(&mut self, last_record: bool) {
        let mut value = std::mem::take(&mut self.reusable_token.content);

        // trim if requested (Java String.trim() strips chars <= U+0020)
        if self.format.trim() {
            let trimmed = value.trim_matches(|c: char| c as u32 <= 0x0020);
            if trimmed.len() != value.len() {
                value = trimmed.to_string();
            }
        }

        // If trailing delimiter, skip the last empty value
        if last_record && self.format.trailing_delimiter() && value.is_empty() {
            return;
        }

        // Map to null if matches nullString
        let mapped: Option<String> = if let Some(null_str) = self.format.null_string() {
            if value == null_str {
                None
            } else {
                Some(value)
            }
        } else {
            Some(value)
        };

        self.record_list.push(mapped);
    }

    /// Initializes the header map from the format configuration.
    /// Mirrors Java's `initializeHeader()`.
    fn initialize_header(&mut self) -> Result<Option<Arc<HashMap<String, usize>>>, CsvError> {
        // Clone needed format data upfront to avoid borrow conflicts
        let hdr_owned: Option<Vec<String>> = self.format.header().map(|h| h.to_vec());
        let ignore_case = self.format.ignore_header_case();
        let allow_missing = self.format.allow_missing_column_names();
        let skip_header_record = self.format.skip_header_record();

        // No header configured
        let hdr = match hdr_owned {
            None => return Ok(None),
            Some(h) => h,
        };

        // header is an empty array => read first record as header (firstRecordAsHeader)
        let header_names: Vec<String> = if hdr.is_empty() {
            // read first record to get header names
            if let Some(first_record) = self.next_record()? {
                first_record.values().iter()
                    .map(|opt| opt.clone().unwrap_or_default())
                    .collect()
            } else {
                Vec::new()
            }
        } else {
            // explicit header provided
            // if skip_header_record, consume one record from the stream
            if skip_header_record {
                self.next_record()?;
            }
            hdr
        };

        // Build the map: name -> index
        // Java uses LinkedHashMap<String, Integer> (insertion-order).
        // For ignoreHeaderCase, Java uses a TreeMap(CASE_INSENSITIVE_ORDER) which stores
        // original-case keys but compares case-insensitively. We store original-case keys
        // and perform case-insensitive lookups at CSVRecord.get_by_name().
        let mut map: HashMap<String, usize> = HashMap::new();

        for (i, name) in header_names.iter().enumerate() {
            if name.is_empty() {
                if !allow_missing {
                    return Err(CsvError::IllegalArgument(format!(
                        "A header name is missing in {:?}",
                        header_names
                    )));
                }
                // allowMissingColumnNames: empty names ARE inserted into the map (Java behavior)
                // Empty name as key — insert unconditionally (no duplicate check for empty names
                // since Java's TreeMap(CASE_INSENSITIVE_ORDER) allows multiple empty entries
                // as separate positions only when ignoring case with allowMissing, but the
                // primary behavior is: put it in regardless).
                map.insert(name.clone(), i);
            } else {
                // For duplicate detection use the same key we'd store
                let lookup_key = if ignore_case {
                    name.to_lowercase()
                } else {
                    name.clone()
                };

                // Check for duplicates using case-insensitive comparison when needed
                let is_duplicate = if ignore_case {
                    map.keys().any(|k| k.to_lowercase() == lookup_key)
                } else {
                    map.contains_key(&lookup_key)
                };

                if is_duplicate {
                    return Err(CsvError::IllegalArgument(format!(
                        "The header contains a duplicate name: \"{}\" in {:?}",
                        name, header_names
                    )));
                }
                // Store original-case key (Java's TreeMap(CASE_INSENSITIVE_ORDER) stores
                // original case but compares case-insensitively)
                map.insert(name.clone(), i);
            }
        }

        Ok(Some(Arc::new(map)))
    }
}

// ── parse factories ────────────────────────────────────────────────────────────

impl CSVParser<std::fs::File> {
    /// Opens a file and returns a parser for it.
    pub fn parse_file(path: impl AsRef<Path>, format: CSVFormat) -> Result<Self, CsvError> {
        let file = std::fs::File::open(path.as_ref())?;
        Self::new(file, format)
    }
}

impl CSVParser<std::io::Cursor<Vec<u8>>> {
    /// Parses a string slice.
    pub fn parse_str(s: &str, format: CSVFormat) -> Result<Self, CsvError> {
        let cursor = std::io::Cursor::new(s.as_bytes().to_vec());
        Self::new(cursor, format)
    }
}

// ── Iterator ──────────────────────────────────────────────────────────────────

pub struct CSVParserIter<R: Read> {
    parser: CSVParser<R>,
    done: bool,
}

impl<R: Read> CSVParserIter<R> {
    fn prefetch(&mut self) -> Option<Result<CSVRecord, CsvError>> {
        if self.done {
            return None;
        }
        match self.parser.next_record() {
            Ok(Some(r)) => Some(Ok(r)),
            Ok(None) => {
                self.done = true;
                None
            }
            Err(e) => {
                self.done = true;
                Some(Err(e))
            }
        }
    }
}

impl<R: Read> Iterator for CSVParserIter<R> {
    type Item = Result<CSVRecord, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.prefetch()
    }
}

impl<R: Read> IntoIterator for CSVParser<R> {
    type Item = Result<CSVRecord, CsvError>;
    type IntoIter = CSVParserIter<R>;

    fn into_iter(self) -> Self::IntoIter {
        CSVParser::into_iter(self)
    }
}
