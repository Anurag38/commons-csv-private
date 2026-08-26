use crate::constants;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::{CsvError, CsvResult};
use crate::quote_mode::QuoteMode;
use std::collections::HashSet;

/// Predefined CSV format variants (Java enum Predefined).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Predefined {
    Default,
    Excel,
    InformixUnload,
    InformixUnloadCsv,
    MongodbCsv,
    MongodbTsv,
    Mysql,
    Oracle,
    PostgresqlCsv,
    PostgresqlText,
    Rfc4180,
    Tdf,
}

impl Predefined {
    /// Returns the CSVFormat for this predefined variant.
    pub fn get_format(&self) -> CSVFormat {
        match self {
            Predefined::Default => CSVFormat::default_format(),
            Predefined::Excel => CSVFormat::excel(),
            Predefined::InformixUnload => CSVFormat::informix_unload(),
            Predefined::InformixUnloadCsv => CSVFormat::informix_unload_csv(),
            Predefined::MongodbCsv => CSVFormat::mongodb_csv(),
            Predefined::MongodbTsv => CSVFormat::mongodb_tsv(),
            Predefined::Mysql => CSVFormat::mysql(),
            Predefined::Oracle => CSVFormat::oracle(),
            Predefined::PostgresqlCsv => CSVFormat::postgresql_csv(),
            Predefined::PostgresqlText => CSVFormat::postgresql_text(),
            Predefined::Rfc4180 => CSVFormat::rfc4180(),
            Predefined::Tdf => CSVFormat::tdf(),
        }
    }

    /// Look up a predefined format by name (e.g. "DEFAULT", "EXCEL", ...).
    pub fn from_name(name: &str) -> CsvResult<Predefined> {
        match name {
            "DEFAULT" | "Default" => Ok(Predefined::Default),
            "EXCEL" | "Excel" => Ok(Predefined::Excel),
            "INFORMIX_UNLOAD" | "InformixUnload" => Ok(Predefined::InformixUnload),
            "INFORMIX_UNLOAD_CSV" | "InformixUnloadCsv" => Ok(Predefined::InformixUnloadCsv),
            "MONGODB_CSV" | "MongodbCsv" => Ok(Predefined::MongodbCsv),
            "MONGODB_TSV" | "MongodbTsv" => Ok(Predefined::MongodbTsv),
            "MYSQL" | "Mysql" => Ok(Predefined::Mysql),
            "ORACLE" | "Oracle" => Ok(Predefined::Oracle),
            "POSTGRESQL_CSV" | "PostgresqlCsv" => Ok(Predefined::PostgresqlCsv),
            "POSTGRESQL_TEXT" | "PostgresqlText" => Ok(Predefined::PostgresqlText),
            "RFC4180" | "Rfc4180" => Ok(Predefined::Rfc4180),
            "TDF" | "Tdf" => Ok(Predefined::Tdf),
            _ => Err(CsvError::IllegalArgument(format!("Unknown predefined format: {}", name))),
        }
    }
}

/// Immutable CSV format specification (mirrors Java CSVFormat).
#[derive(Debug, Clone, PartialEq)]
pub struct CSVFormat {
    pub(crate) delimiter: String,
    pub(crate) quote_character: Option<char>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) escape_character: Option<char>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) record_separator: Option<String>,
    pub(crate) null_string: Option<String>,
    pub(crate) header: Option<Vec<Option<String>>>,
    pub(crate) header_comments: Option<Vec<Option<String>>>,
    pub(crate) skip_header_record: bool,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) trim: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) duplicate_header_mode: DuplicateHeaderMode,
    pub(crate) lenient_eof: bool,
    pub(crate) trailing_data: bool,
    pub(crate) auto_flush: bool,
    pub(crate) max_rows: i64,
}

impl CSVFormat {
    /// Returns a builder pre-populated with this format's settings.
    pub fn builder(&self) -> CSVFormatBuilder {
        CSVFormatBuilder::from_format(self)
    }

    /// Returns the DEFAULT preset format.
    /// DEFAULT: delimiter=',', quote='"', record_separator="\r\n", ignore_empty_lines=true,
    ///          duplicate_header_mode=ALLOW_ALL, all others default (false/null/0)
    pub fn default_format() -> CSVFormat {
        CSVFormat {
            delimiter: String::from(","),
            quote_character: Some('"'),
            quote_mode: None,
            escape_character: None,
            comment_marker: None,
            record_separator: Some(String::from("\r\n")),
            null_string: None,
            header: None,
            header_comments: None,
            skip_header_record: false,
            ignore_surrounding_spaces: false,
            ignore_empty_lines: true,
            ignore_header_case: false,
            trim: false,
            trailing_delimiter: false,
            allow_missing_column_names: false,
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            lenient_eof: false,
            trailing_data: false,
            auto_flush: false,
            max_rows: 0,
        }
    }

    /// Returns the EXCEL preset format.
    /// DEFAULT + ignore_empty_lines=false, allow_missing_column_names=true, trailing_data=true, lenient_eof=true
    pub fn excel() -> CSVFormat {
        CSVFormat {
            ignore_empty_lines: false,
            allow_missing_column_names: true,
            trailing_data: true,
            lenient_eof: true,
            ..CSVFormat::default_format()
        }
    }

    /// Returns the RFC4180 preset format.
    /// DEFAULT + ignore_empty_lines=false
    pub fn rfc4180() -> CSVFormat {
        CSVFormat {
            ignore_empty_lines: false,
            ..CSVFormat::default_format()
        }
    }

    /// Returns the TDF (tab-delimited) preset format.
    /// DEFAULT + delimiter='\t', ignore_surrounding_spaces=true
    pub fn tdf() -> CSVFormat {
        CSVFormat {
            delimiter: String::from("\t"),
            ignore_surrounding_spaces: true,
            ..CSVFormat::default_format()
        }
    }

    /// Returns the MYSQL preset format.
    /// DEFAULT + delimiter='\t', escape='\\', ignore_empty_lines=false, quote=None,
    ///           record_separator='\n', null_string="\\N", quote_mode=ALL_NON_NULL
    pub fn mysql() -> CSVFormat {
        CSVFormat {
            delimiter: String::from("\t"),
            escape_character: Some('\\'),
            ignore_empty_lines: false,
            quote_character: None,
            record_separator: Some(String::from("\n")),
            null_string: Some(String::from("\\N")),
            quote_mode: Some(QuoteMode::AllNonNull),
            ..CSVFormat::default_format()
        }
    }

    /// Returns the ORACLE preset format.
    /// DEFAULT + delimiter=',', escape='\\', ignore_empty_lines=false, quote='"',
    ///           null_string="\\N", trim=true, record_separator=system line separator, quote_mode=MINIMAL
    pub fn oracle() -> CSVFormat {
        CSVFormat {
            delimiter: String::from(","),
            escape_character: Some('\\'),
            ignore_empty_lines: false,
            quote_character: Some('"'),
            null_string: Some(String::from("\\N")),
            trim: true,
            record_separator: Some(String::from("\n")), // System.lineSeparator() — use \n for portability
            quote_mode: Some(QuoteMode::Minimal),
            ..CSVFormat::default_format()
        }
    }

    /// Returns the POSTGRESQL_CSV preset format.
    /// DEFAULT + delimiter=',', escape=None, ignore_empty_lines=false, quote='"',
    ///           record_separator='\n', null_string="", quote_mode=ALL_NON_NULL
    pub fn postgresql_csv() -> CSVFormat {
        CSVFormat {
            delimiter: String::from(","),
            escape_character: None,
            ignore_empty_lines: false,
            quote_character: Some('"'),
            record_separator: Some(String::from("\n")),
            null_string: Some(String::from("")),
            quote_mode: Some(QuoteMode::AllNonNull),
            ..CSVFormat::default_format()
        }
    }

    /// Returns the POSTGRESQL_TEXT preset format.
    /// DEFAULT + delimiter='\t', escape='\\', ignore_empty_lines=false, quote=None,
    ///           record_separator='\n', null_string="\\N", quote_mode=ALL_NON_NULL
    pub fn postgresql_text() -> CSVFormat {
        CSVFormat {
            delimiter: String::from("\t"),
            escape_character: Some('\\'),
            ignore_empty_lines: false,
            quote_character: None,
            record_separator: Some(String::from("\n")),
            null_string: Some(String::from("\\N")),
            quote_mode: Some(QuoteMode::AllNonNull),
            ..CSVFormat::default_format()
        }
    }

    /// Returns the MONGODB_CSV preset format.
    /// DEFAULT + delimiter=',', escape='"', quote='"', quote_mode=MINIMAL
    pub fn mongodb_csv() -> CSVFormat {
        CSVFormat {
            delimiter: String::from(","),
            escape_character: Some('"'),
            quote_character: Some('"'),
            quote_mode: Some(QuoteMode::Minimal),
            ..CSVFormat::default_format()
        }
    }

    /// Returns the MONGODB_TSV preset format.
    /// DEFAULT + delimiter='\t', escape='"', quote='"', quote_mode=MINIMAL, skip_header_record=false
    pub fn mongodb_tsv() -> CSVFormat {
        CSVFormat {
            delimiter: String::from("\t"),
            escape_character: Some('"'),
            quote_character: Some('"'),
            quote_mode: Some(QuoteMode::Minimal),
            skip_header_record: false,
            ..CSVFormat::default_format()
        }
    }

    /// Returns the INFORMIX_UNLOAD preset format.
    /// DEFAULT + delimiter='|', escape='\\', quote='"', record_separator='\n'
    pub fn informix_unload() -> CSVFormat {
        CSVFormat {
            delimiter: String::from("|"),
            escape_character: Some('\\'),
            quote_character: Some('"'),
            record_separator: Some(String::from("\n")),
            ..CSVFormat::default_format()
        }
    }

    /// Returns the INFORMIX_UNLOAD_CSV preset format.
    /// DEFAULT + delimiter=',', quote='"', record_separator='\n'
    pub fn informix_unload_csv() -> CSVFormat {
        CSVFormat {
            delimiter: String::from(","),
            quote_character: Some('"'),
            record_separator: Some(String::from("\n")),
            ..CSVFormat::default_format()
        }
    }

    /// Formats the given values as a CSV record string.
    /// Mirrors Java's CSVFormat.format(Object...) which calls CSVPrinter.printRecord then strips the trailing separator.
    pub fn format(&self, values: &[Option<&str>]) -> CsvResult<String> {
        let mut out = String::new();
        let mut new_record = true;
        for value in values {
            if !new_record {
                out.push_str(&self.delimiter);
            }
            self.print_value(value.as_deref(), &mut out, new_record)?;
            new_record = false;
        }
        if self.trailing_delimiter {
            out.push_str(&self.delimiter);
        }
        Ok(out)
    }

    /// Prints a single value to the output string buffer.
    /// This is the core logic of Java's printWithQuotes / printWithEscapes.
    /// Called by format() and by CSVPrinter.
    pub fn print_value(&self, value: Option<&str>, out: &mut String, new_record: bool) -> CsvResult<()> {
        match value {
            None => {
                // null value: route nullString through the regular value path so that
                // quoting rules (MINIMAL, ALL, etc.) apply correctly.
                // Java CSVPrinter.print(Object) calls printWithQuotes(object, ...) where
                // for null it passes nullString; if no nullString, it skips entirely.
                if let Some(ref ns) = self.null_string.clone() {
                    // Null values: write nullString with quoting only for ALL/NON_NUMERIC modes.
                    // For MINIMAL, ALL_NON_NULL, and NONE: write nullString as a bare literal.
                    // This matches Java CSVFormat behavior where null values in MINIMAL mode
                    // always produce a bare empty field even when new_record=true.
                    let mode = self.quote_mode.unwrap_or(crate::quote_mode::QuoteMode::Minimal);
                    match mode {
                        crate::quote_mode::QuoteMode::All | crate::quote_mode::QuoteMode::NonNumeric => {
                            // Quote the null string
                            self.print_value(Some(ns.as_str()), out, new_record)?;
                        }
                        _ => {
                            // Minimal, AllNonNull, None_: write nullString literally (no quoting)
                            if self.quote_character.is_some() || self.escape_character.is_some() {
                                // Still need to escape special chars within the nullString
                                // but for empty string: just push it (nothing)
                                out.push_str(ns);
                            } else {
                                out.push_str(ns);
                            }
                        }
                    }
                }
                // if null_string is None, write nothing (Java does the same)
            }
            Some(s) => {
                // Apply trim if configured
                let s = if self.trim { s.trim() } else { s };
                if self.quote_character.is_some() {
                    self.print_with_quotes(s, out, new_record)?;
                } else if self.escape_character.is_some() {
                    self.print_with_escapes(s, out)?;
                } else {
                    out.push_str(s);
                }
            }
        }
        Ok(())
    }

    /// Prints a value with quoting logic (mirrors Java printWithQuotes(Object, CharSequence, Appendable, boolean)).
    fn print_with_quotes(&self, char_seq: &str, out: &mut String, new_record: bool) -> CsvResult<()> {
        let quote_char = self.quote_character.unwrap();
        // If escape char not specified, default to quote char
        let escape_char = self.escape_character.unwrap_or(quote_char);
        let quote_mode_policy = self.quote_mode.unwrap_or(QuoteMode::Minimal);

        let delim: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim.len();

        let do_quote;
        match quote_mode_policy {
            QuoteMode::All | QuoteMode::AllNonNull => {
                do_quote = true;
            }
            QuoteMode::NonNumeric => {
                // Since we receive Option<&str>, all values here are strings (non-numeric)
                do_quote = true;
            }
            QuoteMode::None_ => {
                // Use escaping code
                return self.print_with_escapes(char_seq, out);
            }
            QuoteMode::Minimal => {
                let len = char_seq.len();
                if len == 0 {
                    // Always quote an empty token that is first on the line
                    if new_record {
                        do_quote = true;
                    } else {
                        // No encapsulation needed
                        return Ok(());
                    }
                } else {
                    let chars: Vec<char> = char_seq.chars().collect();
                    let first = chars[0];
                    // Quote if starts with char <= '#' or whitespace or comment marker
                    let starts_special = (first as u32) <= ('#' as u32)
                        || first.is_whitespace()
                        || self.comment_marker.map_or(false, |cm| first == cm);
                    if starts_special {
                        do_quote = true;
                    } else {
                        // Check if any char requires quoting
                        let mut needs_quote = false;
                        for (i, &c) in chars.iter().enumerate() {
                            if c == constants::LF
                                || c == constants::CR
                                || c == quote_char
                                || c == escape_char
                                || self.is_delimiter_at(&chars, i, &delim, delim_len)
                            {
                                needs_quote = true;
                                break;
                            }
                        }
                        if !needs_quote {
                            // Check last char
                            let last = *chars.last().unwrap();
                            if Self::is_trim_char(last) || last.is_whitespace() {
                                needs_quote = true;
                            } else if self.ends_with_delimiter_prefix(char_seq, &delim, delim_len) {
                                needs_quote = true;
                            }
                        }
                        do_quote = needs_quote;
                    }
                }
                if !do_quote {
                    out.push_str(char_seq);
                    return Ok(());
                }
            }
        }

        if !do_quote {
            out.push_str(char_seq);
            return Ok(());
        }

        // Encapsulate with quotes
        out.push(quote_char);
        let chars: Vec<char> = char_seq.chars().collect();
        let mut start = 0usize;
        let mut pos = 0usize;
        while pos < chars.len() {
            let c = chars[pos];
            if c == quote_char || c == escape_char {
                // Write segment up to here
                out.push_str(&chars[start..pos].iter().collect::<String>());
                out.push(escape_char);
                start = pos; // restart from the matched char
            }
            pos += 1;
        }
        // Write last segment
        out.push_str(&chars[start..pos].iter().collect::<String>());
        out.push(quote_char);
        Ok(())
    }

    /// Prints a value with escape logic (mirrors Java printWithEscapes(CharSequence, Appendable)).
    fn print_with_escapes(&self, char_seq: &str, out: &mut String) -> CsvResult<()> {
        let escape_char = self.escape_character.unwrap();
        let quote_char = self.quote_character;
        let comment_marker = self.comment_marker;
        let delim: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim.len();

        let chars: Vec<char> = char_seq.chars().collect();
        let len = chars.len();
        let mut start = 0usize;
        let mut pos = 0usize;

        while pos < len {
            let c = chars[pos];
            let is_delim_start = self.is_delimiter_at(&chars, pos, &delim, delim_len);
            let is_cr = c == constants::CR;
            let is_lf = c == constants::LF;
            let is_comment = comment_marker.map_or(false, |cm| pos == 0 && c == cm);
            let is_escape = c == escape_char;
            let is_quote = quote_char.map_or(false, |q| c == q);

            if is_cr || is_lf || is_escape || is_quote || is_delim_start || is_comment {
                // Write segment up to here
                out.push_str(&chars[start..pos].iter().collect::<String>());
                let escaped_char = if is_lf {
                    'n'
                } else if is_cr {
                    'r'
                } else {
                    c
                };
                out.push(escape_char);
                out.push(escaped_char);

                if is_delim_start {
                    for i in 1..delim_len {
                        pos += 1;
                        let dc = chars[pos];
                        out.push(escape_char);
                        out.push(dc);
                    }
                }
                start = pos + 1;
            }
            pos += 1;
        }
        // Write last segment
        out.push_str(&chars[start..pos].iter().collect::<String>());
        Ok(())
    }

    /// Checks if a delimiter match starts at position pos in the chars slice.
    fn is_delimiter_at(&self, chars: &[char], pos: usize, delim: &[char], delim_len: usize) -> bool {
        if delim_len == 0 {
            return false;
        }
        if pos + delim_len > chars.len() {
            return false;
        }
        for i in 0..delim_len {
            if chars[pos + i] != delim[i] {
                return false;
            }
        }
        true
    }

    /// Tests if `charSeq` ends with a prefix of the delimiter (multi-char delimiter ambiguity guard).
    fn ends_with_delimiter_prefix(&self, char_seq: &str, delim: &[char], delim_len: usize) -> bool {
        if delim_len < 2 {
            return false;
        }
        let chars: Vec<char> = char_seq.chars().collect();
        let len = chars.len();
        let start = if len > delim_len - 1 { len - (delim_len - 1) } else { 0 };
        for s in start..len {
            let mut matches = true;
            for j in 0..delim_len {
                let idx = s + j;
                let c = if idx < len { chars[idx] } else { delim[idx - len] };
                if c != delim[j] {
                    matches = false;
                    break;
                }
            }
            if matches {
                return true;
            }
        }
        false
    }

    /// Same test as String::trim (chars <= ' ').
    fn is_trim_char(c: char) -> bool {
        (c as u32) <= (' ' as u32)
    }

    // --- Getters ---

    pub fn get_delimiter(&self) -> &str {
        &self.delimiter
    }

    pub fn get_delimiter_char(&self) -> char {
        self.delimiter.chars().next().unwrap_or(',')
    }

    pub fn get_quote_character(&self) -> Option<char> {
        self.quote_character
    }

    pub fn get_quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn get_escape_character(&self) -> Option<char> {
        self.escape_character
    }

    pub fn get_comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn get_record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn get_null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn get_header(&self) -> Option<&[Option<String>]> {
        self.header.as_deref()
    }

    pub fn get_header_comments(&self) -> Option<&[Option<String>]> {
        self.header_comments.as_deref()
    }

    pub fn get_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn get_ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn get_ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn get_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn get_trim(&self) -> bool {
        self.trim
    }

    pub fn get_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn get_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn get_duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    pub fn get_lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn get_trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn get_auto_flush(&self) -> bool {
        self.auto_flush
    }

    pub fn get_max_rows(&self) -> i64 {
        self.max_rows
    }

    /// Returns true if a comment marker is set.
    pub fn is_commenting_enabled(&self) -> bool {
        self.comment_marker.is_some()
    }

    /// Returns true if escape character is set.
    pub fn is_escape_character_set(&self) -> bool {
        self.escape_character.is_some()
    }

    /// Returns true if quote character is set.
    pub fn is_quote_character_set(&self) -> bool {
        self.quote_character.is_some()
    }

    /// Returns true if null string is set.
    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    /// Validates the format, returning an error if misconfigured.
    /// Mirrors Java CSVFormat.validate().
    pub fn validate(&self) -> CsvResult<()> {
        // quoteChar cannot be same as delimiter
        if let Some(qc) = self.quote_character {
            if self.delimiter.contains(qc) {
                return Err(CsvError::IllegalArgument(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    qc
                )));
            }
        }
        // escape cannot be same as delimiter
        if let Some(ec) = self.escape_character {
            if self.delimiter.contains(ec) {
                return Err(CsvError::IllegalArgument(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    ec
                )));
            }
        }
        // commentMarker cannot be same as delimiter
        if let Some(cm) = self.comment_marker {
            if self.delimiter.contains(cm) {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    cm
                )));
            }
        }
        // quoteChar and commentMarker cannot be same
        if let (Some(qc), Some(cm)) = (self.quote_character, self.comment_marker) {
            if qc == cm {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    cm
                )));
            }
        }
        // escape and commentMarker cannot be same
        if let (Some(ec), Some(cm)) = (self.escape_character, self.comment_marker) {
            if ec == cm {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    cm
                )));
            }
        }
        // NONE quote mode requires escape char
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::None_) {
            return Err(CsvError::IllegalArgument(
                "Quote mode set to NONE but no escape character is set".to_string(),
            ));
        }
        // Validate headers for duplicates
        if let Some(ref headers) = self.header {
            if self.duplicate_header_mode != DuplicateHeaderMode::AllowAll {
                let empty_duplicates_allowed =
                    self.duplicate_header_mode == DuplicateHeaderMode::AllowEmpty;
                let mut dup_check: HashSet<String> = HashSet::new();
                for header in headers {
                    let hstr = header.as_deref().unwrap_or("");
                    let blank = hstr.trim().is_empty();
                    let key = if blank { String::new() } else { hstr.to_string() };
                    let contains = !dup_check.insert(key.clone());
                    if contains && !(blank && empty_duplicates_allowed) {
                        return Err(CsvError::IllegalArgument(format!(
                            "The header contains a duplicate name: \"{}\" in {:?}. If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                            hstr, headers
                        )));
                    }
                }
            }
        }
        Ok(())
    }
}

/// Builder for CSVFormat (mirrors Java CSVFormat.Builder).
#[derive(Debug, Clone)]
pub struct CSVFormatBuilder {
    format: CSVFormat,
}

impl CSVFormatBuilder {
    /// Creates a new builder from scratch with DEFAULT settings.
    pub fn new() -> Self {
        CSVFormatBuilder {
            format: CSVFormat::default_format(),
        }
    }

    /// Creates a builder from an existing format.
    pub fn from_format(fmt: &CSVFormat) -> Self {
        CSVFormatBuilder {
            format: fmt.clone(),
        }
    }

    /// Builds and returns the CSVFormat, running validation.
    pub fn get(self) -> CsvResult<CSVFormat> {
        self.format.validate()?;
        Ok(self.format)
    }

    pub fn set_delimiter(mut self, delimiter: &str) -> Self {
        // Check for line break
        if delimiter.contains(constants::CR) || delimiter.contains(constants::LF) {
            // Return self unchanged (caller should use validate)
            return self;
        }
        if delimiter.is_empty() {
            return self;
        }
        self.format.delimiter = delimiter.to_string();
        self
    }

    pub fn set_quote(mut self, quote: Option<char>) -> Self {
        self.format.quote_character = quote;
        self
    }

    pub fn set_escape(mut self, escape: Option<char>) -> Self {
        self.format.escape_character = escape;
        self
    }

    pub fn set_comment_marker(mut self, marker: Option<char>) -> Self {
        self.format.comment_marker = marker;
        self
    }

    pub fn set_record_separator(mut self, sep: Option<&str>) -> Self {
        self.format.record_separator = sep.map(|s| s.to_string());
        self
    }

    pub fn set_null_string(mut self, s: Option<&str>) -> Self {
        self.format.null_string = s.map(|v| v.to_string());
        self
    }

    pub fn set_quote_mode(mut self, mode: Option<QuoteMode>) -> Self {
        self.format.quote_mode = mode;
        self
    }

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        self.format.duplicate_header_mode = mode;
        self
    }

    pub fn set_header(mut self, header: Option<Vec<Option<String>>>) -> Self {
        self.format.header = header;
        self
    }

    pub fn set_header_comments(mut self, comments: Option<Vec<Option<String>>>) -> Self {
        self.format.header_comments = comments;
        self
    }

    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.format.skip_header_record = v;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.format.ignore_surrounding_spaces = v;
        self
    }

    pub fn set_ignore_empty_lines(mut self, v: bool) -> Self {
        self.format.ignore_empty_lines = v;
        self
    }

    pub fn set_ignore_header_case(mut self, v: bool) -> Self {
        self.format.ignore_header_case = v;
        self
    }

    pub fn set_trim(mut self, v: bool) -> Self {
        self.format.trim = v;
        self
    }

    pub fn set_trailing_delimiter(mut self, v: bool) -> Self {
        self.format.trailing_delimiter = v;
        self
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.format.allow_missing_column_names = v;
        self
    }

    pub fn set_lenient_eof(mut self, v: bool) -> Self {
        self.format.lenient_eof = v;
        self
    }

    pub fn set_trailing_data(mut self, v: bool) -> Self {
        self.format.trailing_data = v;
        self
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.format.auto_flush = v;
        self
    }

    pub fn set_max_rows(mut self, max: i64) -> Self {
        self.format.max_rows = max;
        self
    }
}

impl Default for CSVFormatBuilder {
    fn default() -> Self {
        CSVFormatBuilder::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_preset() {
        let fmt = CSVFormat::default_format();
        assert_eq!(fmt.delimiter, ",");
        assert_eq!(fmt.quote_character, Some('"'));
        assert_eq!(fmt.record_separator, Some("\r\n".to_string()));
        assert!(fmt.ignore_empty_lines);
        assert_eq!(fmt.duplicate_header_mode, DuplicateHeaderMode::AllowAll);
        assert!(!fmt.ignore_surrounding_spaces);
        assert!(!fmt.trim);
        assert!(fmt.escape_character.is_none());
        assert!(fmt.comment_marker.is_none());
    }

    #[test]
    fn test_excel_preset() {
        let fmt = CSVFormat::excel();
        assert_eq!(fmt.delimiter, ",");
        assert_eq!(fmt.quote_character, Some('"'));
        assert!(!fmt.ignore_empty_lines);
        assert!(fmt.allow_missing_column_names);
        assert!(fmt.trailing_data);
        assert!(fmt.lenient_eof);
    }

    #[test]
    fn test_rfc4180_preset() {
        let fmt = CSVFormat::rfc4180();
        assert_eq!(fmt.delimiter, ",");
        assert_eq!(fmt.quote_character, Some('"'));
        assert!(!fmt.ignore_empty_lines);
    }

    #[test]
    fn test_tdf_preset() {
        let fmt = CSVFormat::tdf();
        assert_eq!(fmt.delimiter, "\t");
        assert!(fmt.ignore_surrounding_spaces);
        assert!(fmt.ignore_empty_lines);
    }

    #[test]
    fn test_mysql_preset() {
        let fmt = CSVFormat::mysql();
        assert_eq!(fmt.delimiter, "\t");
        assert_eq!(fmt.escape_character, Some('\\'));
        assert!(!fmt.ignore_empty_lines);
        assert_eq!(fmt.quote_character, None);
        assert_eq!(fmt.record_separator, Some("\n".to_string()));
        assert_eq!(fmt.null_string, Some("\\N".to_string()));
        assert_eq!(fmt.quote_mode, Some(QuoteMode::AllNonNull));
    }

    #[test]
    fn test_postgresql_csv_preset() {
        let fmt = CSVFormat::postgresql_csv();
        assert_eq!(fmt.delimiter, ",");
        assert_eq!(fmt.escape_character, None);
        assert!(!fmt.ignore_empty_lines);
        assert_eq!(fmt.quote_character, Some('"'));
        assert_eq!(fmt.record_separator, Some("\n".to_string()));
        assert_eq!(fmt.null_string, Some("".to_string()));
        assert_eq!(fmt.quote_mode, Some(QuoteMode::AllNonNull));
    }

    #[test]
    fn test_postgresql_text_preset() {
        let fmt = CSVFormat::postgresql_text();
        assert_eq!(fmt.delimiter, "\t");
        assert_eq!(fmt.escape_character, Some('\\'));
        assert!(!fmt.ignore_empty_lines);
        assert_eq!(fmt.quote_character, None);
        assert_eq!(fmt.null_string, Some("\\N".to_string()));
        assert_eq!(fmt.quote_mode, Some(QuoteMode::AllNonNull));
    }

    #[test]
    fn test_mongodb_csv_preset() {
        let fmt = CSVFormat::mongodb_csv();
        assert_eq!(fmt.delimiter, ",");
        assert_eq!(fmt.escape_character, Some('"'));
        assert_eq!(fmt.quote_character, Some('"'));
        assert_eq!(fmt.quote_mode, Some(QuoteMode::Minimal));
    }

    #[test]
    fn test_mongodb_tsv_preset() {
        let fmt = CSVFormat::mongodb_tsv();
        assert_eq!(fmt.delimiter, "\t");
        assert_eq!(fmt.escape_character, Some('"'));
        assert_eq!(fmt.quote_character, Some('"'));
        assert_eq!(fmt.quote_mode, Some(QuoteMode::Minimal));
        assert!(!fmt.skip_header_record);
    }

    #[test]
    fn test_informix_unload_preset() {
        let fmt = CSVFormat::informix_unload();
        assert_eq!(fmt.delimiter, "|");
        assert_eq!(fmt.escape_character, Some('\\'));
        assert_eq!(fmt.quote_character, Some('"'));
        assert_eq!(fmt.record_separator, Some("\n".to_string()));
    }

    #[test]
    fn test_informix_unload_csv_preset() {
        let fmt = CSVFormat::informix_unload_csv();
        assert_eq!(fmt.delimiter, ",");
        assert_eq!(fmt.quote_character, Some('"'));
        assert_eq!(fmt.record_separator, Some("\n".to_string()));
        assert!(fmt.escape_character.is_none());
    }

    #[test]
    fn test_oracle_preset() {
        let fmt = CSVFormat::oracle();
        assert_eq!(fmt.delimiter, ",");
        assert_eq!(fmt.escape_character, Some('\\'));
        assert!(!fmt.ignore_empty_lines);
        assert_eq!(fmt.quote_character, Some('"'));
        assert_eq!(fmt.null_string, Some("\\N".to_string()));
        assert!(fmt.trim);
        assert_eq!(fmt.quote_mode, Some(QuoteMode::Minimal));
    }

    #[test]
    fn test_validate_quote_equals_delimiter() {
        let fmt = CSVFormat {
            delimiter: String::from("\""),
            quote_character: Some('"'),
            ..CSVFormat::default_format()
        };
        assert!(fmt.validate().is_err());
    }

    #[test]
    fn test_validate_escape_equals_delimiter() {
        let fmt = CSVFormat {
            delimiter: String::from("\\"),
            escape_character: Some('\\'),
            ..CSVFormat::default_format()
        };
        assert!(fmt.validate().is_err());
    }

    #[test]
    fn test_validate_comment_equals_delimiter() {
        let fmt = CSVFormat {
            delimiter: String::from("#"),
            comment_marker: Some('#'),
            ..CSVFormat::default_format()
        };
        assert!(fmt.validate().is_err());
    }

    #[test]
    fn test_validate_none_mode_no_escape() {
        let fmt = CSVFormat {
            quote_mode: Some(QuoteMode::None_),
            escape_character: None,
            ..CSVFormat::default_format()
        };
        assert!(fmt.validate().is_err());
    }

    #[test]
    fn test_validate_none_mode_with_escape_ok() {
        let fmt = CSVFormat {
            quote_mode: Some(QuoteMode::None_),
            escape_character: Some('\\'),
            ..CSVFormat::default_format()
        };
        assert!(fmt.validate().is_ok());
    }

    #[test]
    fn test_validate_duplicate_header_disallow() {
        let fmt = CSVFormat {
            header: Some(vec![
                Some("a".to_string()),
                Some("a".to_string()),
            ]),
            duplicate_header_mode: DuplicateHeaderMode::Disallow,
            ..CSVFormat::default_format()
        };
        assert!(fmt.validate().is_err());
    }

    #[test]
    fn test_validate_duplicate_header_allow_all() {
        let fmt = CSVFormat {
            header: Some(vec![
                Some("a".to_string()),
                Some("a".to_string()),
            ]),
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            ..CSVFormat::default_format()
        };
        assert!(fmt.validate().is_ok());
    }

    #[test]
    fn test_format_simple() {
        let fmt = CSVFormat::default_format();
        let result = fmt.format(&[Some("a"), Some("b"), Some("c")]).unwrap();
        assert_eq!(result, "a,b,c");
    }

    #[test]
    fn test_format_with_quotes() {
        let fmt = CSVFormat::default_format();
        // Value with comma should be quoted (MINIMAL mode)
        let result = fmt.format(&[Some("a,b"), Some("c")]).unwrap();
        assert_eq!(result, "\"a,b\",c");
    }

    #[test]
    fn test_format_null_value() {
        let fmt = CSVFormat::default_format();
        // null_string is None, so null produces empty
        let result = fmt.format(&[None, Some("b")]).unwrap();
        assert_eq!(result, ",b");
    }

    #[test]
    fn test_format_null_with_null_string() {
        let fmt = CSVFormat {
            null_string: Some("NULL".to_string()),
            ..CSVFormat::default_format()
        };
        let result = fmt.format(&[None, Some("b")]).unwrap();
        assert_eq!(result, "NULL,b");
    }

    #[test]
    fn test_format_escape_quote() {
        let fmt = CSVFormat::default_format();
        // Value with double quote should be quoted and the quote doubled
        let result = fmt.format(&[Some("say \"hello\"")]).unwrap();
        assert_eq!(result, "\"say \"\"hello\"\"\"");
    }

    #[test]
    fn test_format_with_escape_char() {
        // MYSQL-like: no quote, has escape
        let fmt = CSVFormat::mysql();
        // Tab in value should be escaped
        let result = fmt.format(&[Some("a\tb"), Some("c")]).unwrap();
        assert_eq!(result, "a\\\tb\tc");
    }

    #[test]
    fn test_format_empty_first_value_minimal() {
        let fmt = CSVFormat::default_format();
        // Empty first value at start of line should be quoted
        let result = fmt.format(&[Some(""), Some("b")]).unwrap();
        assert_eq!(result, "\"\",b");
    }

    #[test]
    fn test_builder_roundtrip() {
        let fmt = CSVFormat::default_format();
        let fmt2 = fmt.builder().get().unwrap();
        assert_eq!(fmt, fmt2);
    }

    #[test]
    fn test_predefined_from_name() {
        assert_eq!(Predefined::from_name("DEFAULT").unwrap(), Predefined::Default);
        assert_eq!(Predefined::from_name("EXCEL").unwrap(), Predefined::Excel);
        assert_eq!(Predefined::from_name("MYSQL").unwrap(), Predefined::Mysql);
        assert!(Predefined::from_name("UNKNOWN").is_err());
    }
}
