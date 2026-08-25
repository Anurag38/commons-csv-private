use std::collections::HashSet;
use crate::error::{CsvError, Result};
use crate::quote_mode::QuoteMode;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::constants;

/// Specifies the format of a CSV file for parsing and writing.
#[derive(Debug, Clone)]
pub struct CsvFormat {
    pub(crate) delimiter: String,
    pub(crate) quote_char: Option<char>,
    pub(crate) escape_char: Option<char>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) record_separator: Option<String>,
    pub(crate) null_string: Option<String>,
    pub(crate) headers: Option<Vec<String>>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) skip_header_record: bool,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) duplicate_header_mode: DuplicateHeaderMode,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) auto_flush: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trim: bool,
    pub(crate) lenient_eof: bool,
    pub(crate) trailing_data: bool,
    pub(crate) max_rows: i64,
}

impl CsvFormat {
    /// Creates a new Builder for this format.
    pub fn builder(&self) -> Builder {
        Builder::from_format(self.clone())
    }

    /// Creates a new default Builder.
    pub fn new_builder() -> Builder {
        Builder::create()
    }

    /// Creates a new format with the specified delimiter (all other fields default/null).
    pub fn new_format(delimiter: char) -> CsvFormat {
        Builder {
            format: CsvFormat {
                delimiter: delimiter.to_string(),
                quote_char: None,
                escape_char: None,
                comment_marker: None,
                record_separator: None,
                null_string: None,
                headers: None,
                header_comments: None,
                skip_header_record: false,
                ignore_empty_lines: false,
                ignore_surrounding_spaces: false,
                ignore_header_case: false,
                allow_missing_column_names: false,
                duplicate_header_mode: DuplicateHeaderMode::AllowAll,
                quote_mode: None,
                auto_flush: false,
                trailing_delimiter: false,
                trim: false,
                lenient_eof: false,
                trailing_data: false,
                max_rows: 0,
            },
        }
        .build_unchecked()
    }

    /// Returns the delimiter string.
    pub fn delimiter_string(&self) -> &str {
        &self.delimiter
    }

    /// Returns the first character of the delimiter.
    pub fn delimiter(&self) -> char {
        self.delimiter.chars().next().unwrap_or(',')
    }

    /// Returns the delimiter as a char array.
    pub fn delimiter_chars(&self) -> Vec<char> {
        self.delimiter.chars().collect()
    }

    /// Returns the quote character, if set.
    pub fn quote_char(&self) -> Option<char> {
        self.quote_char
    }

    /// Returns the escape character, if set.
    pub fn escape_char(&self) -> Option<char> {
        self.escape_char
    }

    /// Returns the comment marker, if set.
    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    /// Returns the record separator string, if set.
    pub fn record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    /// Returns the null string representation, if set.
    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    /// Returns the header names, if set.
    pub fn headers(&self) -> Option<&[String]> {
        self.headers.as_deref()
    }

    /// Returns the header comments, if set.
    pub fn header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    /// Returns whether to skip the header record when reading.
    pub fn is_skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    /// Returns whether empty lines are ignored.
    pub fn is_ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    /// Returns whether surrounding spaces are ignored.
    pub fn is_ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    /// Returns whether header case is ignored.
    pub fn is_ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    /// Returns whether missing column names are allowed.
    pub fn is_allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    /// Returns the duplicate header mode.
    pub fn duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    /// Returns the quote mode, if set.
    pub fn quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    /// Returns whether auto-flush is enabled.
    pub fn is_auto_flush(&self) -> bool {
        self.auto_flush
    }

    /// Returns whether a trailing delimiter is appended.
    pub fn is_trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    /// Returns whether values are trimmed.
    pub fn is_trim(&self) -> bool {
        self.trim
    }

    /// Returns whether lenient EOF handling is enabled.
    pub fn is_lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    /// Returns whether trailing data is allowed.
    pub fn is_trailing_data(&self) -> bool {
        self.trailing_data
    }

    /// Returns the maximum number of rows to parse (0 = unlimited).
    pub fn max_rows(&self) -> i64 {
        self.max_rows
    }

    /// Returns whether comments are supported.
    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    /// Returns whether escape character is set.
    pub fn is_escape_char_set(&self) -> bool {
        self.escape_char.is_some()
    }

    /// Returns whether quote character is set.
    pub fn is_quote_char_set(&self) -> bool {
        self.quote_char.is_some()
    }

    /// Returns whether null string is set.
    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    /// Validates this format configuration. Returns an error if misconfigured.
    pub fn validate(&self) -> Result<()> {
        let delim = &self.delimiter;
        if let Some(qc) = self.quote_char {
            if delim.contains(qc) {
                return Err(CsvError::Validation(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    qc
                )));
            }
        }
        if let Some(ec) = self.escape_char {
            if delim.contains(ec) {
                return Err(CsvError::Validation(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    ec
                )));
            }
        }
        if let Some(cm) = self.comment_marker {
            if delim.contains(cm) {
                return Err(CsvError::Validation(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if let (Some(qc), Some(cm)) = (self.quote_char, self.comment_marker) {
            if qc == cm {
                return Err(CsvError::Validation(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if let (Some(ec), Some(cm)) = (self.escape_char, self.comment_marker) {
            if ec == cm {
                return Err(CsvError::Validation(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if self.escape_char.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err(CsvError::Validation(
                "Quote mode set to NONE but no escape character is set".to_string(),
            ));
        }
        // Validate headers
        if let Some(ref headers) = self.headers {
            if self.duplicate_header_mode != DuplicateHeaderMode::AllowAll {
                let empty_dups_allowed = self.duplicate_header_mode == DuplicateHeaderMode::AllowEmpty;
                let mut seen: HashSet<String> = HashSet::new();
                for header in headers {
                    let blank = header.trim().is_empty();
                    let key = if blank { "".to_string() } else { header.clone() };
                    let contained = !seen.insert(key.clone());
                    if contained && !(blank && empty_dups_allowed) {
                        return Err(CsvError::Validation(format!(
                            "The header contains a duplicate name: \"{}\" in {:?}. If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                            header, headers
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    /// Check if char at pos is the start of the delimiter in charseq.
    fn is_delimiter(ch0: char, charseq: &str, start_index: usize, delim: &[char]) -> bool {
        if delim.is_empty() || ch0 != delim[0] {
            return false;
        }
        let chars: Vec<char> = charseq.chars().collect();
        if start_index + delim.len() > chars.len() {
            return false;
        }
        for i in 1..delim.len() {
            if chars[start_index + i] != delim[i] {
                return false;
            }
        }
        true
    }

    /// Tests whether a value ends with a proper prefix of the multi-char delimiter
    /// (would cause parse ambiguity: parser could misread the end of this field as
    /// the start of the next delimiter).
    fn ends_with_delimiter_prefix(charseq: &str, delim: &[char]) -> bool {
        if delim.len() < 2 {
            return false;
        }
        let chars: Vec<char> = charseq.chars().collect();
        let len = chars.len();
        // Check if value ends with delim[0..prefix_len] for prefix_len in 1..delim.len()
        for prefix_len in 1..delim.len() {
            if len < prefix_len {
                continue;
            }
            let start = len - prefix_len;
            if chars[start..] == delim[..prefix_len] {
                return true;
            }
        }
        false
    }

    /// Returns true if char is a trim char (code <= SP = 0x20).
    fn is_trim_char(c: char) -> bool {
        c <= ' '
    }

    /// Prints a single value to the given writer, quoting and escaping as needed.
    /// `value` is already resolved (null handling should be done before calling this for null).
    /// `is_null` indicates if the original value was null (for QuoteMode handling).
    pub fn print_value<W: std::fmt::Write>(
        &self,
        value: &str,
        out: &mut W,
        new_record: bool,
    ) -> std::result::Result<(), std::fmt::Error> {
        self.print_value_internal(value, false, out, new_record)
    }

    /// Prints a null value.
    pub fn print_null_value<W: std::fmt::Write>(
        &self,
        out: &mut W,
        new_record: bool,
    ) -> std::result::Result<(), std::fmt::Error> {
        // Write delimiter prefix for non-first fields
        if !new_record {
            out.write_str(&self.delimiter)?;
        }
        // If no null_string configured, write nothing (field is truly empty/absent)
        let null_str = match self.null_string.as_deref() {
            None => return Ok(()),
            Some(s) => s,
        };
        // Quote null_string when quote mode requires it
        if self.quote_mode == Some(QuoteMode::All) && self.quote_char.is_some() {
            let qc = self.quote_char.unwrap();
            out.write_char(qc)?;
            out.write_str(null_str)?;
            out.write_char(qc)?;
        } else {
            out.write_str(null_str)?;
        }
        Ok(())
    }

    fn print_value_internal<W: std::fmt::Write>(
        &self,
        value: &str,
        _is_null: bool,
        out: &mut W,
        new_record: bool,
    ) -> std::result::Result<(), std::fmt::Error> {
        if !new_record {
            out.write_str(&self.delimiter)?;
        }
        if self.is_quote_char_set() {
            self.print_with_quotes_internal(value, _is_null, out, new_record)
        } else if self.is_escape_char_set() {
            self.print_with_escapes_internal(value, out)
        } else {
            out.write_str(value)
        }
    }

    /// Prints a value with quoting. Called only when quote char is set.
    pub fn print_with_quotes<W: std::fmt::Write>(
        &self,
        value: &str,
        out: &mut W,
    ) -> std::result::Result<(), std::fmt::Error> {
        self.print_with_quotes_internal(value, false, out, false)
    }

    fn print_with_quotes_internal<W: std::fmt::Write>(
        &self,
        value: &str,
        is_null: bool,
        out: &mut W,
        new_record: bool,
    ) -> std::result::Result<(), std::fmt::Error> {
        let delim: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim.len();
        let quote_char = self.quote_char.unwrap();
        // If escape char not specified, default to quote char (RFC doubling)
        let escape_char = self.escape_char.unwrap_or(quote_char);

        let quote_mode = self.quote_mode.unwrap_or(QuoteMode::Minimal);

        let do_quote: bool;
        match quote_mode {
            QuoteMode::All | QuoteMode::AllNonNull => {
                do_quote = true;
            }
            QuoteMode::NonNumeric => {
                // In our context, is_null means it came from a JSON null (not number)
                // Non-numeric: quote non-numbers. We treat all strings as non-numeric here.
                do_quote = true;
            }
            QuoteMode::None => {
                // Use escape mode
                self.print_with_escapes_internal(value, out)?;
                return Ok(());
            }
            QuoteMode::Minimal => {
                let chars: Vec<char> = value.chars().collect();
                let len = chars.len();
                if len == 0 {
                    // Empty: quote only if first field in record
                    if new_record {
                        out.write_char(quote_char)?;
                        out.write_char(quote_char)?;
                    }
                    // else: write nothing (already wrote delimiter above)
                    return Ok(());
                }
                // Check leading char
                let first = chars[0];
                if (first as u32) <= (constants::COMMENT as u32)
                    || first.is_whitespace()
                    || (self.is_comment_marker_set() && Some(first) == self.comment_marker)
                {
                    // Must quote
                    return self.write_quoted(value, &chars, quote_char, escape_char, out);
                }
                // Check for special chars in the middle
                let mut needs_quote = false;
                for i in 0..len {
                    let c = chars[i];
                    if c == constants::LF
                        || c == constants::CR
                        || c == quote_char
                        || c == escape_char
                        || Self::is_delimiter(c, value, i, &delim)
                    {
                        needs_quote = true;
                        break;
                    }
                }
                if !needs_quote {
                    // Check trailing
                    let last = chars[len - 1];
                    if Self::is_trim_char(last) || last.is_whitespace() {
                        needs_quote = true;
                    } else if Self::ends_with_delimiter_prefix(value, &delim) {
                        needs_quote = true;
                    }
                }
                if !needs_quote {
                    out.write_str(value)?;
                    return Ok(());
                }
                return self.write_quoted(value, &chars, quote_char, escape_char, out);
            }
        }

        if do_quote {
            let chars: Vec<char> = value.chars().collect();
            self.write_quoted(value, &chars, quote_char, escape_char, out)?;
        } else {
            out.write_str(value)?;
        }
        Ok(())
    }

    fn write_quoted<W: std::fmt::Write>(
        &self,
        value: &str,
        chars: &[char],
        quote_char: char,
        escape_char: char,
        out: &mut W,
    ) -> std::result::Result<(), std::fmt::Error> {
        let len = chars.len();
        out.write_char(quote_char)?;
        let mut start = 0usize;
        let mut pos = 0usize;
        while pos < len {
            let c = chars[pos];
            if c == quote_char || c == escape_char {
                // Write segment up to here
                if pos > start {
                    let seg: String = chars[start..pos].iter().collect();
                    out.write_str(&seg)?;
                }
                out.write_char(escape_char)?;
                start = pos;
            }
            pos += 1;
        }
        // Write remaining
        if pos > start {
            let seg: String = chars[start..pos].iter().collect();
            out.write_str(&seg)?;
        }
        out.write_char(quote_char)?;
        Ok(())
    }

    /// Prints a value with escape sequences. Called only when escape char is set.
    pub fn print_with_escapes<W: std::fmt::Write>(
        &self,
        value: &str,
        out: &mut W,
    ) -> std::result::Result<(), std::fmt::Error> {
        self.print_with_escapes_internal(value, out)
    }

    fn print_with_escapes_internal<W: std::fmt::Write>(
        &self,
        value: &str,
        out: &mut W,
    ) -> std::result::Result<(), std::fmt::Error> {
        let escape = match self.escape_char {
            Some(e) => e,
            None => return out.write_str(value),
        };
        let delim: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim.len();
        let quote_set = self.quote_char.is_some();
        let quote = self.quote_char.unwrap_or('\0');
        let comment_set = self.comment_marker.is_some();
        let comment_char = self.comment_marker.unwrap_or('\0');

        let chars: Vec<char> = value.chars().collect();
        let end = chars.len();
        let mut start = 0usize;
        let mut pos = 0usize;

        while pos < end {
            let c = chars[pos];
            let is_delim_start = Self::is_delimiter(c, value, pos, &delim);
            let is_cr = c == constants::CR;
            let is_lf = c == constants::LF;
            let is_comment = comment_set && pos == 0 && c == comment_char;

            if is_cr || is_lf || c == escape || (quote_set && c == quote) || is_delim_start || is_comment {
                // write segment up until this char
                if pos > start {
                    let seg: String = chars[start..pos].iter().collect();
                    out.write_str(&seg)?;
                }
                // escape the char (LF -> n, CR -> r, else as-is)
                let escaped = if is_lf { 'n' } else if is_cr { 'r' } else { c };
                out.write_char(escape)?;
                out.write_char(escaped)?;
                if is_delim_start && delim_len > 1 {
                    for i in 1..delim_len {
                        pos += 1;
                        let dc = chars[pos];
                        out.write_char(escape)?;
                        out.write_char(dc)?;
                    }
                }
                start = pos + 1;
            }
            pos += 1;
        }
        // write last segment
        if pos > start {
            let seg: String = chars[start..pos].iter().collect();
            out.write_str(&seg)?;
        }
        Ok(())
    }
}

impl std::fmt::Display for CsvFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Delimiter=<{}>", self.delimiter)?;
        if let Some(ec) = self.escape_char {
            write!(f, " Escape=<{}>", ec)?;
        }
        if let Some(qc) = self.quote_char {
            write!(f, " QuoteChar=<{}>", qc)?;
        }
        if let Some(qm) = self.quote_mode {
            write!(f, " QuoteMode=<{:?}>", qm)?;
        }
        if let Some(cm) = self.comment_marker {
            write!(f, " CommentStart=<{}>", cm)?;
        }
        if let Some(ref ns) = self.null_string {
            write!(f, " NullString=<{}>", ns)?;
        }
        if let Some(ref rs) = self.record_separator {
            write!(f, " RecordSeparator=<{}>", rs)?;
        }
        if self.ignore_empty_lines {
            write!(f, " EmptyLines:ignored")?;
        }
        if self.ignore_surrounding_spaces {
            write!(f, " SurroundingSpaces:ignored")?;
        }
        if self.ignore_header_case {
            write!(f, " IgnoreHeaderCase:ignored")?;
        }
        write!(f, " SkipHeaderRecord:{}", self.skip_header_record)?;
        if let Some(ref hc) = self.header_comments {
            write!(f, " HeaderComments:{:?}", hc)?;
        }
        if let Some(ref h) = self.headers {
            write!(f, " Header:{:?}", h)?;
        }
        Ok(())
    }
}

impl PartialEq for CsvFormat {
    fn eq(&self, other: &Self) -> bool {
        self.delimiter == other.delimiter
            && self.quote_char == other.quote_char
            && self.escape_char == other.escape_char
            && self.comment_marker == other.comment_marker
            && self.record_separator == other.record_separator
            && self.null_string == other.null_string
            && self.headers == other.headers
            && self.header_comments == other.header_comments
            && self.skip_header_record == other.skip_header_record
            && self.ignore_empty_lines == other.ignore_empty_lines
            && self.ignore_surrounding_spaces == other.ignore_surrounding_spaces
            && self.ignore_header_case == other.ignore_header_case
            && self.allow_missing_column_names == other.allow_missing_column_names
            && self.duplicate_header_mode == other.duplicate_header_mode
            && self.quote_mode == other.quote_mode
            && self.auto_flush == other.auto_flush
            && self.trailing_delimiter == other.trailing_delimiter
            && self.trim == other.trim
            && self.lenient_eof == other.lenient_eof
            && self.trailing_data == other.trailing_data
            && self.max_rows == other.max_rows
    }
}

impl Eq for CsvFormat {}

/// Predefined formats enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Predefined {
    Default,
    Excel,
    InformixUnload,
    InformixUnloadCsv,
    MongoDBCsv,
    MongoDBTsv,
    MySQL,
    Oracle,
    PostgreSQLCsv,
    PostgreSQLText,
    RFC4180,
    TDF,
}

impl Predefined {
    /// Returns the CsvFormat for this predefined variant (alias for get_format).
    pub fn get_format(&self) -> CsvFormat {
        self.format()
    }

    pub fn format(&self) -> CsvFormat {
        match self {
            Predefined::Default => default_format(),
            Predefined::Excel => excel_format(),
            Predefined::InformixUnload => informix_unload_format(),
            Predefined::InformixUnloadCsv => informix_unload_csv_format(),
            Predefined::MongoDBCsv => mongodb_csv_format(),
            Predefined::MongoDBTsv => mongodb_tsv_format(),
            Predefined::MySQL => mysql_format(),
            Predefined::Oracle => oracle_format(),
            Predefined::PostgreSQLCsv => postgresql_csv_format(),
            Predefined::PostgreSQLText => postgresql_text_format(),
            Predefined::RFC4180 => rfc4180_format(),
            Predefined::TDF => tdf_format(),
        }
    }

    pub fn value_of(name: &str) -> Option<Predefined> {
        match name {
            "Default" | "DEFAULT" => Some(Predefined::Default),
            "Excel" | "EXCEL" => Some(Predefined::Excel),
            "InformixUnload" | "INFORMIX_UNLOAD" => Some(Predefined::InformixUnload),
            "InformixUnloadCsv" | "INFORMIX_UNLOAD_CSV" => Some(Predefined::InformixUnloadCsv),
            "MongoDBCsv" | "MONGODB_CSV" => Some(Predefined::MongoDBCsv),
            "MongoDBTsv" | "MONGODB_TSV" => Some(Predefined::MongoDBTsv),
            "MySQL" | "MYSQL" => Some(Predefined::MySQL),
            "Oracle" | "ORACLE" => Some(Predefined::Oracle),
            "PostgreSQLCsv" | "POSTGRESQL_CSV" => Some(Predefined::PostgreSQLCsv),
            "PostgreSQLText" | "POSTGRESQL_TEXT" => Some(Predefined::PostgreSQLText),
            "RFC4180" => Some(Predefined::RFC4180),
            "TDF" => Some(Predefined::TDF),
            _ => None,
        }
    }
}

// ─── Predefined format constructors ──────────────────────────────────────────

/// DEFAULT: comma delimiter, double-quote, CRLF record sep, ignoreEmptyLines=true, MINIMAL quoting.
pub fn default_format() -> CsvFormat {
    Builder::create().build_unchecked()
}

/// RFC4180: same as DEFAULT but ignoreEmptyLines=false.
pub fn rfc4180_format() -> CsvFormat {
    Builder::create()
        .set_ignore_empty_lines(false)
        .build_unchecked()
}

/// EXCEL: ignoreEmptyLines=false, allowMissingColumnNames=true, trailingData=true, lenientEof=true.
pub fn excel_format() -> CsvFormat {
    Builder::create()
        .set_ignore_empty_lines(false)
        .set_allow_missing_column_names(true)
        .set_trailing_data(true)
        .set_lenient_eof(true)
        .build_unchecked()
}

/// TDF: tab delimiter, ignoreSurroundingSpaces=true.
pub fn tdf_format() -> CsvFormat {
    Builder::create()
        .set_delimiter('\t')
        .set_ignore_surrounding_spaces(true)
        .build_unchecked()
}

/// MYSQL: tab delimiter, backslash escape, ignoreEmptyLines=false, no quote, LF sep, nullString=\\N, ALL_NON_NULL.
pub fn mysql_format() -> CsvFormat {
    Builder::create()
        .set_delimiter('\t')
        .set_escape_char('\\')
        .set_ignore_empty_lines(false)
        .set_quote_char_option(None)
        .set_record_separator("\n")
        .set_null_string("\\N")
        .set_quote_mode(QuoteMode::AllNonNull)
        .build_unchecked()
}

/// INFORMIX_UNLOAD: pipe delimiter, backslash escape, double-quote, LF record sep.
pub fn informix_unload_format() -> CsvFormat {
    Builder::create()
        .set_delimiter('|')
        .set_escape_char('\\')
        .set_quote_char('"')
        .set_record_separator("\n")
        .build_unchecked()
}

/// INFORMIX_UNLOAD_CSV: comma delimiter, double-quote, LF record sep.
pub fn informix_unload_csv_format() -> CsvFormat {
    Builder::create()
        .set_delimiter(',')
        .set_quote_char('"')
        .set_record_separator("\n")
        .build_unchecked()
}

/// MONGODB_CSV: comma delimiter, escape=", quote=", MINIMAL quoting.
pub fn mongodb_csv_format() -> CsvFormat {
    Builder::create()
        .set_delimiter(',')
        .set_escape_char('"')
        .set_quote_char('"')
        .set_quote_mode(QuoteMode::Minimal)
        .build_unchecked()
}

/// MONGODB_TSV: tab delimiter, escape=", quote=", MINIMAL quoting, skipHeaderRecord=false.
pub fn mongodb_tsv_format() -> CsvFormat {
    Builder::create()
        .set_delimiter('\t')
        .set_escape_char('"')
        .set_quote_char('"')
        .set_quote_mode(QuoteMode::Minimal)
        .set_skip_header_record(false)
        .build_unchecked()
}

/// ORACLE: comma delimiter, backslash escape, ignoreEmptyLines=false, double-quote,
/// nullString=\\N, trim=true, LF record sep (System.lineSeparator() on Linux), MINIMAL.
pub fn oracle_format() -> CsvFormat {
    Builder::create()
        .set_delimiter(',')
        .set_escape_char('\\')
        .set_ignore_empty_lines(false)
        .set_quote_char('"')
        .set_null_string("\\N")
        .set_trim(true)
        .set_record_separator("\n")  // System.lineSeparator() on Linux = "\n"
        .set_quote_mode(QuoteMode::Minimal)
        .build_unchecked()
}

/// POSTGRESQL_CSV: comma delimiter, no escape, ignoreEmptyLines=false, double-quote,
/// LF record sep, nullString="", ALL_NON_NULL.
pub fn postgresql_csv_format() -> CsvFormat {
    Builder::create()
        .set_delimiter(',')
        .set_escape_char_option(None)
        .set_ignore_empty_lines(false)
        .set_quote_char('"')
        .set_record_separator("\n")
        .set_null_string("")
        .set_quote_mode(QuoteMode::AllNonNull)
        .build_unchecked()
}

/// POSTGRESQL_TEXT: tab delimiter, backslash escape, ignoreEmptyLines=false, no quote,
/// LF record sep, nullString=\\N, ALL_NON_NULL.
pub fn postgresql_text_format() -> CsvFormat {
    Builder::create()
        .set_delimiter('\t')
        .set_escape_char('\\')
        .set_ignore_empty_lines(false)
        .set_quote_char_option(None)
        .set_record_separator("\n")
        .set_null_string("\\N")
        .set_quote_mode(QuoteMode::AllNonNull)
        .build_unchecked()
}

// ─── Builder ─────────────────────────────────────────────────────────────────

/// Builder for CsvFormat.
#[derive(Debug, Clone)]
pub struct Builder {
    format: CsvFormat,
}

impl Builder {
    /// Creates a new default Builder.
    pub fn create() -> Self {
        Builder {
            format: CsvFormat {
                delimiter: ",".to_string(),
                quote_char: Some('"'),
                escape_char: None,
                comment_marker: None,
                record_separator: Some("\r\n".to_string()),
                null_string: None,
                headers: None,
                header_comments: None,
                skip_header_record: false,
                ignore_empty_lines: true,
                ignore_surrounding_spaces: false,
                ignore_header_case: false,
                allow_missing_column_names: false,
                duplicate_header_mode: DuplicateHeaderMode::AllowAll,
                quote_mode: Some(QuoteMode::Minimal),
                auto_flush: false,
                trailing_delimiter: false,
                trim: false,
                lenient_eof: false,
                trailing_data: false,
                max_rows: 0,
            },
        }
    }

    /// Creates a builder from an existing format.
    pub fn from_format(format: CsvFormat) -> Self {
        Builder { format }
    }

    /// Builds and validates the format.
    pub fn build(self) -> Result<CsvFormat> {
        self.format.validate()?;
        Ok(self.format)
    }

    /// Builds without validation (for predefined formats).
    pub(crate) fn build_unchecked(self) -> CsvFormat {
        self.format
    }

    /// Alias for build() matching Java's Builder.get().
    pub fn get(self) -> Result<CsvFormat> {
        self.build()
    }

    pub fn set_delimiter(mut self, delimiter: char) -> Self {
        self.format.delimiter = delimiter.to_string();
        self
    }

    pub fn set_delimiter_str(mut self, delimiter: &str) -> Self {
        self.format.delimiter = delimiter.to_string();
        self
    }

    pub fn set_quote_char(mut self, quote: char) -> Self {
        self.format.quote_char = Some(quote);
        self
    }

    pub fn set_quote_char_option(mut self, quote: Option<char>) -> Self {
        self.format.quote_char = quote;
        self
    }

    pub fn set_escape_char(mut self, escape: char) -> Self {
        self.format.escape_char = Some(escape);
        self
    }

    pub fn set_escape_char_option(mut self, escape: Option<char>) -> Self {
        self.format.escape_char = escape;
        self
    }

    pub fn set_comment_marker(mut self, marker: char) -> Self {
        self.format.comment_marker = Some(marker);
        self
    }

    pub fn set_comment_marker_option(mut self, marker: Option<char>) -> Self {
        self.format.comment_marker = marker;
        self
    }

    pub fn set_record_separator(mut self, sep: &str) -> Self {
        self.format.record_separator = Some(sep.to_string());
        self
    }

    pub fn set_record_separator_option(mut self, sep: Option<&str>) -> Self {
        self.format.record_separator = sep.map(|s| s.to_string());
        self
    }

    pub fn set_null_string(mut self, null_string: &str) -> Self {
        self.format.null_string = Some(null_string.to_string());
        self
    }

    pub fn set_header(mut self, headers: Vec<String>) -> Self {
        self.format.headers = Some(headers);
        self
    }

    pub fn set_header_comments(mut self, comments: Vec<String>) -> Self {
        self.format.header_comments = Some(comments);
        self
    }

    pub fn set_skip_header_record(mut self, skip: bool) -> Self {
        self.format.skip_header_record = skip;
        self
    }

    pub fn set_ignore_empty_lines(mut self, ignore: bool) -> Self {
        self.format.ignore_empty_lines = ignore;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, ignore: bool) -> Self {
        self.format.ignore_surrounding_spaces = ignore;
        self
    }

    pub fn set_ignore_header_case(mut self, ignore: bool) -> Self {
        self.format.ignore_header_case = ignore;
        self
    }

    pub fn set_allow_missing_column_names(mut self, allow: bool) -> Self {
        self.format.allow_missing_column_names = allow;
        self
    }

    pub fn set_allow_duplicate_header_names(mut self, allow: bool) -> Self {
        self.format.duplicate_header_mode = if allow {
            DuplicateHeaderMode::AllowAll
        } else {
            DuplicateHeaderMode::Disallow
        };
        self
    }

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        self.format.duplicate_header_mode = mode;
        self
    }

    pub fn set_quote_mode(mut self, mode: QuoteMode) -> Self {
        self.format.quote_mode = Some(mode);
        self
    }

    pub fn set_quote_mode_option(mut self, mode: Option<QuoteMode>) -> Self {
        self.format.quote_mode = mode;
        self
    }

    pub fn set_auto_flush(mut self, auto_flush: bool) -> Self {
        self.format.auto_flush = auto_flush;
        self
    }

    pub fn set_trailing_delimiter(mut self, trailing: bool) -> Self {
        self.format.trailing_delimiter = trailing;
        self
    }

    pub fn set_trim(mut self, trim: bool) -> Self {
        self.format.trim = trim;
        self
    }

    pub fn set_lenient_eof(mut self, lenient: bool) -> Self {
        self.format.lenient_eof = lenient;
        self
    }

    pub fn set_trailing_data(mut self, trailing: bool) -> Self {
        self.format.trailing_data = trailing;
        self
    }

    pub fn set_max_rows(mut self, max: i64) -> Self {
        self.format.max_rows = max;
        self
    }
}
