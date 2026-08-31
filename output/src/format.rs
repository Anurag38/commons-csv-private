use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;

/// Ports Java `CSVFormat` — immutable CSV format specification.
#[derive(Debug, Clone)]
pub struct CsvFormat {
    pub(crate) delimiter: String,
    pub(crate) quote_char: Option<char>,
    pub(crate) escape_char: Option<char>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) record_separator: String,
    pub(crate) null_string: Option<String>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) trim: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) skip_header_record: bool,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) lenient_eof: bool,
    pub(crate) trailing_data: bool,
    pub(crate) duplicate_header_mode: DuplicateHeaderMode,
    pub(crate) max_rows: i64,
    pub(crate) header: Option<Vec<String>>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) auto_flush: bool,
    /// Quoted version of the null string (used when quote_mode == ALL)
    pub(crate) quoted_null_string: Option<String>,
}

impl CsvFormat {
    /// Build a "DEFAULT" format: comma delimiter, double-quote, CRLF, ignoreEmptyLines=true, ALLOW_ALL dup headers.
    fn new_default() -> Self {
        CsvFormat {
            delimiter: ",".to_string(),
            quote_char: Some('"'),
            escape_char: None,
            comment_marker: None,
            record_separator: "\r\n".to_string(),
            null_string: None,
            quote_mode: None,
            ignore_empty_lines: true,
            ignore_surrounding_spaces: false,
            trim: false,
            trailing_delimiter: false,
            skip_header_record: false,
            allow_missing_column_names: false,
            ignore_header_case: false,
            lenient_eof: false,
            trailing_data: false,
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            max_rows: 0,
            header: None,
            header_comments: None,
            auto_flush: false,
            quoted_null_string: None,
        }
    }

    /// Recompute the quoted_null_string from the current quote_char and null_string.
    fn compute_quoted_null_string(&mut self) {
        self.quoted_null_string = match (&self.quote_char, &self.null_string) {
            (Some(q), Some(ns)) => Some(format!("{}{}{}", q, ns, q)),
            _ => None,
        };
    }

    /// Default format: comma delimiter, double-quote, CRLF, ignore empty lines, ALLOW_ALL dup headers.
    pub fn default_format() -> Self {
        Self::new_default()
    }

    /// Creates a new format with only the given delimiter set (all other fields at defaults).
    /// Ports Java `CSVFormat.newFormat(char delimiter)`.
    pub fn new_format(delimiter: char) -> Self {
        let mut f = CsvFormat {
            delimiter: delimiter.to_string(),
            quote_char: None,
            escape_char: None,
            comment_marker: None,
            record_separator: "\r\n".to_string(),
            null_string: None,
            quote_mode: None,
            ignore_empty_lines: false,
            ignore_surrounding_spaces: false,
            trim: false,
            trailing_delimiter: false,
            skip_header_record: false,
            allow_missing_column_names: false,
            ignore_header_case: false,
            lenient_eof: false,
            trailing_data: false,
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            max_rows: 0,
            header: None,
            header_comments: None,
            auto_flush: false,
            quoted_null_string: None,
        };
        f.compute_quoted_null_string();
        f
    }

    /// Looks up a predefined format by its name.
    /// Ports Java `CSVFormat.valueOf(String)`.
    pub fn value_of(name: &str) -> Result<Self, CsvError> {
        match name {
            "DEFAULT" => Ok(Self::default_format()),
            "EXCEL" => Ok(Self::excel()),
            "INFORMIX_UNLOAD" => Ok(Self::informix_unload()),
            "INFORMIX_UNLOAD_CSV" => Ok(Self::informix_unload_csv()),
            "MONGODB_CSV" => Ok(Self::mongodb_csv()),
            "MONGODB_TSV" => Ok(Self::mongodb_tsv()),
            "MYSQL" => Ok(Self::mysql()),
            "ORACLE" => Ok(Self::oracle()),
            "POSTGRESQL_CSV" => Ok(Self::postgresql_csv()),
            "POSTGRESQL_TEXT" => Ok(Self::postgresql_text()),
            "RFC4180" => Ok(Self::rfc4180()),
            "TDF" => Ok(Self::tdf()),
            _ => Err(CsvError::FormatConfig(format!(
                "Unknown predefined format: \"{}\"",
                name
            ))),
        }
    }

    /// Excel-compatible format.
    pub fn excel() -> Self {
        let mut f = Self::new_default();
        f.ignore_empty_lines = false;
        f.allow_missing_column_names = true;
        f.trailing_data = true;
        f.lenient_eof = true;
        f
    }

    /// RFC 4180 format.
    pub fn rfc4180() -> Self {
        let mut f = Self::new_default();
        f.ignore_empty_lines = false;
        f
    }

    /// Tab-delimited format.
    pub fn tdf() -> Self {
        let mut f = Self::new_default();
        f.delimiter = "\t".to_string();
        f.ignore_surrounding_spaces = true;
        f
    }

    /// MySQL format.
    pub fn mysql() -> Self {
        let mut f = Self::new_default();
        f.delimiter = "\t".to_string();
        f.escape_char = Some('\\');
        f.ignore_empty_lines = false;
        f.quote_char = None;
        f.record_separator = "\n".to_string();
        f.null_string = Some("\\N".to_string());
        f.quote_mode = Some(QuoteMode::AllNonNull);
        f.compute_quoted_null_string();
        f
    }

    /// MongoDB CSV format.
    pub fn mongodb_csv() -> Self {
        let mut f = Self::new_default();
        f.delimiter = ",".to_string();
        f.escape_char = Some('"');
        f.quote_char = Some('"');
        f.quote_mode = Some(QuoteMode::Minimal);
        f.compute_quoted_null_string();
        f
    }

    /// MongoDB TSV format.
    pub fn mongodb_tsv() -> Self {
        let mut f = Self::new_default();
        f.delimiter = "\t".to_string();
        f.escape_char = Some('"');
        f.quote_char = Some('"');
        f.quote_mode = Some(QuoteMode::Minimal);
        f.skip_header_record = false;
        f.compute_quoted_null_string();
        f
    }

    /// Informix UNLOAD format.
    pub fn informix_unload() -> Self {
        let mut f = Self::new_default();
        f.delimiter = "|".to_string();
        f.escape_char = Some('\\');
        f.quote_char = Some('"');
        f.record_separator = "\n".to_string();
        f.compute_quoted_null_string();
        f
    }

    /// Informix UNLOAD CSV format.
    pub fn informix_unload_csv() -> Self {
        let mut f = Self::new_default();
        f.delimiter = ",".to_string();
        f.quote_char = Some('"');
        f.record_separator = "\n".to_string();
        f.compute_quoted_null_string();
        f
    }

    /// Oracle format.
    pub fn oracle() -> Self {
        let mut f = Self::new_default();
        f.delimiter = ",".to_string();
        f.escape_char = Some('\\');
        f.ignore_empty_lines = false;
        f.quote_char = Some('"');
        f.null_string = Some("\\N".to_string());
        f.trim = true;
        f.record_separator = std::env::var("LINE_SEP_OVERRIDE")
            .unwrap_or_else(|_| {
                // Match Java System.lineSeparator()
                if cfg!(windows) {
                    "\r\n".to_string()
                } else {
                    "\n".to_string()
                }
            });
        f.quote_mode = Some(QuoteMode::Minimal);
        f.compute_quoted_null_string();
        f
    }

    /// PostgreSQL CSV format.
    pub fn postgresql_csv() -> Self {
        let mut f = Self::new_default();
        f.delimiter = ",".to_string();
        f.escape_char = None;
        f.ignore_empty_lines = false;
        f.quote_char = Some('"');
        f.record_separator = "\n".to_string();
        f.null_string = Some("".to_string());
        f.quote_mode = Some(QuoteMode::AllNonNull);
        f.compute_quoted_null_string();
        f
    }

    /// PostgreSQL TEXT format.
    pub fn postgresql_text() -> Self {
        let mut f = Self::new_default();
        f.delimiter = "\t".to_string();
        f.escape_char = Some('\\');
        f.ignore_empty_lines = false;
        f.quote_char = None;
        f.record_separator = "\n".to_string();
        f.null_string = Some("\\N".to_string());
        f.quote_mode = Some(QuoteMode::AllNonNull);
        f.compute_quoted_null_string();
        f
    }

    /// Return a builder pre-populated with this format's settings.
    pub fn builder(&self) -> Builder {
        Builder::from_format(self)
    }

    // ---- Accessors ----

    pub fn delimiter(&self) -> &str {
        &self.delimiter
    }

    pub fn quote_char(&self) -> Option<char> {
        self.quote_char
    }

    pub fn escape_char(&self) -> Option<char> {
        self.escape_char
    }

    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn record_separator(&self) -> &str {
        &self.record_separator
    }

    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn quote_mode(&self) -> Option<QuoteMode> {
        self.quote_mode
    }

    pub fn ignore_empty_lines(&self) -> bool {
        self.ignore_empty_lines
    }

    pub fn ignore_surrounding_spaces(&self) -> bool {
        self.ignore_surrounding_spaces
    }

    pub fn trim(&self) -> bool {
        self.trim
    }

    pub fn trailing_delimiter(&self) -> bool {
        self.trailing_delimiter
    }

    pub fn skip_header_record(&self) -> bool {
        self.skip_header_record
    }

    pub fn allow_missing_column_names(&self) -> bool {
        self.allow_missing_column_names
    }

    pub fn ignore_header_case(&self) -> bool {
        self.ignore_header_case
    }

    pub fn lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn duplicate_header_mode(&self) -> DuplicateHeaderMode {
        self.duplicate_header_mode
    }

    pub fn max_rows(&self) -> i64 {
        self.max_rows
    }

    pub fn header(&self) -> Option<&[String]> {
        self.header.as_deref()
    }

    pub fn header_comments(&self) -> Option<&[String]> {
        self.header_comments.as_deref()
    }

    pub fn auto_flush(&self) -> bool {
        self.auto_flush
    }

    /// Check whether comments are enabled (comment_marker is set).
    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    /// Check whether the escape char is set.
    pub fn is_escape_character_set(&self) -> bool {
        self.escape_char.is_some()
    }

    /// Check whether a quote char is set.
    pub fn is_quote_char_set(&self) -> bool {
        self.quote_char.is_some()
    }

    /// Check whether a null string has been defined.
    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    #[allow(dead_code)]
    fn delimiter_chars(&self) -> Vec<char> {
        self.delimiter.chars().collect()
    }

    fn is_delimiter_start(&self, ch: char, seq: &[char], pos: usize) -> bool {
        let delim: Vec<char> = self.delimiter.chars().collect();
        if delim.is_empty() || ch != delim[0] {
            return false;
        }
        if pos + delim.len() > seq.len() {
            return false;
        }
        for i in 1..delim.len() {
            if seq[pos + i] != delim[i] {
                return false;
            }
        }
        true
    }

    fn ends_with_delimiter_prefix(&self, chars: &[char]) -> bool {
        let delim: Vec<char> = self.delimiter.chars().collect();
        if delim.len() <= 1 {
            return false;
        }
        // Check if the value ends with a prefix of the delimiter (length 1..delim.len()-1)
        for prefix_len in 1..delim.len() {
            if chars.len() >= prefix_len {
                let tail = &chars[chars.len() - prefix_len..];
                if tail == &delim[..prefix_len] {
                    return true;
                }
            }
        }
        false
    }

    fn is_trim_char(c: char) -> bool {
        c <= ' '
    }

    /// Validate the format (throws if configuration is inconsistent).
    pub fn validate(&self) -> Result<(), CsvError> {
        if let Some(qc) = self.quote_char {
            if self.delimiter.contains(qc) {
                return Err(CsvError::FormatConfig(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')",
                    qc
                )));
            }
        }
        if let Some(ec) = self.escape_char {
            if self.delimiter.contains(ec) {
                return Err(CsvError::FormatConfig(format!(
                    "The escape character and the delimiter cannot be the same ('{}')",
                    ec
                )));
            }
        }
        if let Some(cm) = self.comment_marker {
            if self.delimiter.contains(cm) {
                return Err(CsvError::FormatConfig(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')",
                    cm
                )));
            }
            if Some(cm) == self.quote_char {
                return Err(CsvError::FormatConfig(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')",
                    cm
                )));
            }
            if Some(cm) == self.escape_char {
                return Err(CsvError::FormatConfig(format!(
                    "The comment start and the escape character cannot be the same ('{}')",
                    cm
                )));
            }
        }
        if self.escape_char.is_none() && self.quote_mode == Some(QuoteMode::None) {
            return Err(CsvError::FormatConfig(
                "Quote mode set to NONE but no escape character is set".to_string(),
            ));
        }
        // Validate headers for duplicate mode
        if let Some(headers) = &self.header {
            if self.duplicate_header_mode != DuplicateHeaderMode::AllowAll {
                use std::collections::HashSet;
                let mut seen: HashSet<&str> = HashSet::new();
                let allow_empty = self.duplicate_header_mode == DuplicateHeaderMode::AllowEmpty;
                for h in headers {
                    let blank = h.trim().is_empty();
                    let key: &str = if blank { "" } else { h.as_str() };
                    let already = !seen.insert(key);
                    if already && !(blank && allow_empty) {
                        return Err(CsvError::FormatConfig(format!(
                            "The header contains a duplicate name: \"{}\" in {:?}. If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                            h, headers
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    // ---- Printing ----

    #[allow(dead_code)]
    fn escape_char_for_writing(&self) -> char {
        match (self.escape_char, self.quote_char) {
            (Some(e), _) => e,
            (None, Some(q)) => q,
            _ => 0 as char,
        }
    }

    /// Print a single value to the output string. Equivalent to Java's print(Object, Appendable, boolean).
    pub fn print_value(&self, value: Option<&str>, out: &mut String, new_record: bool) -> Result<(), CsvError> {
        // Determine the char sequence to print
        let owned_seq: String;
        let char_seq: &str = match value {
            None => {
                // null value
                if self.null_string.is_none() {
                    ""
                } else if self.quote_mode == Some(QuoteMode::All) {
                    // use quoted_null_string
                    owned_seq = self.quoted_null_string.clone().unwrap_or_default();
                    // For null in ALL mode: append delimiter if not new record, then the quoted null, raw
                    if !new_record {
                        out.push_str(&self.delimiter);
                    }
                    out.push_str(&owned_seq);
                    return Ok(());
                } else {
                    owned_seq = self.null_string.clone().unwrap();
                    &owned_seq
                }
            }
            Some(s) => s,
        };

        let char_seq = if self.trim {
            char_seq.trim()
        } else {
            char_seq
        };

        // For null values, append without quoting
        if value.is_none() {
            if !new_record {
                out.push_str(&self.delimiter);
            }
            out.push_str(char_seq);
            return Ok(());
        }

        // Non-null value
        if !new_record {
            out.push_str(&self.delimiter);
        }

        if self.is_quote_char_set() {
            self.print_with_quotes_str(value, char_seq, out, new_record)?;
        } else if self.is_escape_character_set() {
            self.print_with_escapes_str(char_seq, out)?;
        } else {
            out.push_str(char_seq);
        }
        Ok(())
    }

    fn print_with_escapes_str(&self, char_seq: &str, out: &mut String) -> Result<(), CsvError> {
        out.reserve(char_seq.len() * 2);
        let chars: Vec<char> = char_seq.chars().collect();
        let delim_chars: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim_chars.len();
        let escape = self.escape_char.unwrap();
        let quote_set = self.is_quote_char_set();
        let quote = if quote_set { self.quote_char.unwrap() } else { 0 as char };
        let comment_set = self.is_comment_marker_set();
        let comment_char = if comment_set { self.comment_marker.unwrap() } else { 0 as char };

        let mut start = 0usize;
        let mut pos = 0usize;
        let end = chars.len();

        while pos < end {
            let c = chars[pos];
            let is_delim_start = self.is_delimiter_start(c, &chars, pos);
            let is_cr = c == '\r';
            let is_lf = c == '\n';
            let is_comment_leading = comment_set && pos == 0 && c == comment_char;

            if is_cr || is_lf || c == escape || (quote_set && c == quote) || is_delim_start || is_comment_leading {
                // Write segment up to here
                if pos > start {
                    out.push_str(&chars[start..pos].iter().collect::<String>());
                }
                let esc_char = if is_lf { 'n' } else if is_cr { 'r' } else { c };
                out.push(escape);
                out.push(esc_char);

                if is_delim_start {
                    for _i in 1..delim_len {
                        pos += 1;
                        out.push(escape);
                        out.push(chars[pos]);
                    }
                }
                start = pos + 1;
            }
            pos += 1;
        }
        if pos > start {
            out.push_str(&chars[start..pos].iter().collect::<String>());
        }
        Ok(())
    }

    fn print_with_quotes_str(&self, _object: Option<&str>, char_seq: &str, out: &mut String, new_record: bool) -> Result<(), CsvError> {
        out.reserve(char_seq.len() * 2);
        let chars: Vec<char> = char_seq.chars().collect();
        let len = chars.len();
        let delim_chars: Vec<char> = self.delimiter.chars().collect();
        let _delim_len = delim_chars.len();
        let quote_char_val = self.quote_char.unwrap();
        let escape_char_val = if self.is_escape_character_set() {
            self.escape_char.unwrap()
        } else {
            quote_char_val
        };

        let quote_mode_policy = self.quote_mode.unwrap_or(QuoteMode::Minimal);

        let mut do_quote = false;
        let mut start_pos = 0usize;

        match quote_mode_policy {
            QuoteMode::All | QuoteMode::AllNonNull => {
                do_quote = true;
            }
            QuoteMode::NonNumeric => {
                // We're working on &str, can't do instanceof Number. Quote if not numeric.
                // For string values, always quote.
                do_quote = true;
            }
            QuoteMode::None => {
                // Use escape mode
                self.print_with_escapes_str(char_seq, out)?;
                return Ok(());
            }
            QuoteMode::Minimal => {
                if len == 0 {
                    if new_record {
                        do_quote = true;
                    }
                } else {
                    let c = chars[0];
                    // Quote if first char is <= '#' or is whitespace or is comment marker
                    if (c as u32) <= ('#' as u32) || c.is_whitespace()
                        || (self.is_comment_marker_set() && c == self.comment_marker.unwrap())
                    {
                        do_quote = true;
                    } else {
                        let mut p = 0usize;
                        while p < len {
                            let ch = chars[p];
                            if ch == '\n' || ch == '\r' || ch == quote_char_val || ch == escape_char_val
                                || self.is_delimiter_start(ch, &chars, p)
                            {
                                do_quote = true;
                                start_pos = p;
                                break;
                            }
                            p += 1;
                        }
                        if !do_quote {
                            // Check trailing
                            let last = chars[len - 1];
                            if Self::is_trim_char(last) || last.is_whitespace() || self.ends_with_delimiter_prefix(&chars) {
                                do_quote = true;
                            }
                            start_pos = len; // Will be adjusted below
                        }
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

        // We need to quote: output opening quote
        out.push(quote_char_val);
        let mut pos = if quote_mode_policy == QuoteMode::Minimal && start_pos < len {
            // Write the part before start_pos unescaped
            out.push_str(&chars[0..start_pos].iter().collect::<String>());
            start_pos
        } else {
            0
        };
        let mut seg_start = pos;

        while pos < len {
            let c = chars[pos];
            if c == quote_char_val || c == escape_char_val {
                // Write up to here
                out.push_str(&chars[seg_start..pos].iter().collect::<String>());
                out.push(escape_char_val);
                seg_start = pos;
            }
            pos += 1;
        }
        out.push_str(&chars[seg_start..pos].iter().collect::<String>());
        out.push(quote_char_val);
        Ok(())
    }

    /// Outputs the trailing delimiter (if set) followed by the record separator.
    pub fn println(&self, out: &mut String) -> Result<(), CsvError> {
        if self.trailing_delimiter {
            out.push_str(&self.delimiter);
        }
        out.push_str(&self.record_separator);
        Ok(())
    }

    /// Print a complete record of values followed by the record separator.
    pub fn print_record(&self, out: &mut String, values: &[Option<&str>]) -> Result<(), CsvError> {
        for (i, v) in values.iter().enumerate() {
            self.print_value(*v, out, i == 0)?;
        }
        self.println(out)?;
        Ok(())
    }

    /// Format values as a single record string (no record separator at end).
    pub fn format(&self, values: &[Option<&str>]) -> Result<String, CsvError> {
        let mut out = String::new();
        for (i, v) in values.iter().enumerate() {
            self.print_value(*v, &mut out, i == 0)?;
        }
        Ok(out)
    }

    /// Format/quote a single value for output.
    pub fn quote_value(&self, value: &str) -> Result<String, CsvError> {
        let mut out = String::new();
        self.print_value(Some(value), &mut out, true)?;
        Ok(out)
    }
}

/// Builder for `CsvFormat`.
#[derive(Debug, Clone)]
pub struct Builder {
    format: CsvFormat,
}

impl Builder {
    pub fn new() -> Self {
        // Default builder: comma delimiter, double-quote, CRLF, ignoreEmptyLines=true, ALLOW_ALL
        Builder {
            format: CsvFormat::new_default(),
        }
    }

    pub fn from_format(fmt: &CsvFormat) -> Self {
        Builder {
            format: fmt.clone(),
        }
    }

    pub fn build(self) -> Result<CsvFormat, CsvError> {
        let fmt = self.format;
        fmt.validate()?;
        Ok(fmt)
    }

    /// Java's Builder.get() — same as build() but panics on invalid config.
    /// Convenience for predefined format construction.
    pub fn get(self) -> CsvFormat {
        self.build().expect("Invalid CsvFormat configuration")
    }

    pub fn set_delimiter(mut self, delimiter: impl Into<String>) -> Self {
        self.format.delimiter = delimiter.into();
        self
    }

    pub fn set_quote(mut self, quote: Option<char>) -> Self {
        self.format.quote_char = quote;
        self.format.compute_quoted_null_string();
        self
    }

    pub fn set_escape(mut self, escape: Option<char>) -> Self {
        self.format.escape_char = escape;
        self
    }

    pub fn set_comment_marker(mut self, marker: Option<char>) -> Self {
        self.format.comment_marker = marker;
        self
    }

    pub fn set_record_separator(mut self, sep: impl Into<String>) -> Self {
        self.format.record_separator = sep.into();
        self
    }

    pub fn set_null_string(mut self, s: Option<String>) -> Self {
        self.format.null_string = s;
        self.format.compute_quoted_null_string();
        self
    }

    pub fn set_quote_mode(mut self, mode: Option<QuoteMode>) -> Self {
        self.format.quote_mode = mode;
        self
    }

    pub fn set_ignore_empty_lines(mut self, v: bool) -> Self {
        self.format.ignore_empty_lines = v;
        self
    }

    pub fn set_ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.format.ignore_surrounding_spaces = v;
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

    pub fn set_skip_header_record(mut self, v: bool) -> Self {
        self.format.skip_header_record = v;
        self
    }

    pub fn set_allow_missing_column_names(mut self, v: bool) -> Self {
        self.format.allow_missing_column_names = v;
        self
    }

    pub fn set_ignore_header_case(mut self, v: bool) -> Self {
        self.format.ignore_header_case = v;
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

    pub fn set_duplicate_header_mode(mut self, mode: DuplicateHeaderMode) -> Self {
        self.format.duplicate_header_mode = mode;
        self
    }

    pub fn set_max_rows(mut self, rows: i64) -> Self {
        self.format.max_rows = rows;
        self
    }

    pub fn set_header(mut self, header: Option<Vec<String>>) -> Self {
        self.format.header = header;
        self
    }

    pub fn set_header_comments(mut self, comments: Option<Vec<String>>) -> Self {
        self.format.header_comments = comments;
        self
    }

    pub fn set_auto_flush(mut self, v: bool) -> Self {
        self.format.auto_flush = v;
        self
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

// Predefined format constants (lazy statics would be ideal, but since Java uses static finals,
// we provide constructor functions that match Java's static constants).
// The actual "constant" pattern in Rust is through functions or lazy_static.
// For now, expose via the above methods on CsvFormat.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_format() {
        let f = CsvFormat::default_format();
        assert_eq!(f.delimiter(), ",");
        assert_eq!(f.quote_char(), Some('"'));
        assert_eq!(f.escape_char(), None);
        assert_eq!(f.record_separator(), "\r\n");
        assert_eq!(f.ignore_empty_lines(), true);
        assert_eq!(f.duplicate_header_mode(), DuplicateHeaderMode::AllowAll);
        assert_eq!(f.quote_mode(), None);
        assert_eq!(f.null_string(), None);
    }

    #[test]
    fn test_excel_format() {
        let f = CsvFormat::excel();
        assert_eq!(f.delimiter(), ",");
        assert_eq!(f.quote_char(), Some('"'));
        assert_eq!(f.ignore_empty_lines(), false);
        assert_eq!(f.allow_missing_column_names(), true);
        assert_eq!(f.trailing_data(), true);
        assert_eq!(f.lenient_eof(), true);
        assert_eq!(f.record_separator(), "\r\n");
        assert_eq!(f.duplicate_header_mode(), DuplicateHeaderMode::AllowAll);
    }

    #[test]
    fn test_rfc4180_format() {
        let f = CsvFormat::rfc4180();
        assert_eq!(f.delimiter(), ",");
        assert_eq!(f.quote_char(), Some('"'));
        assert_eq!(f.record_separator(), "\r\n");
        assert_eq!(f.ignore_empty_lines(), false);
    }

    #[test]
    fn test_tdf_format() {
        let f = CsvFormat::tdf();
        assert_eq!(f.delimiter(), "\t");
        assert_eq!(f.ignore_surrounding_spaces(), true);
        assert_eq!(f.quote_char(), Some('"'));
    }

    #[test]
    fn test_mysql_format() {
        let f = CsvFormat::mysql();
        assert_eq!(f.delimiter(), "\t");
        assert_eq!(f.escape_char(), Some('\\'));
        assert_eq!(f.ignore_empty_lines(), false);
        assert_eq!(f.quote_char(), None);
        assert_eq!(f.record_separator(), "\n");
        assert_eq!(f.null_string(), Some("\\N"));
        assert_eq!(f.quote_mode(), Some(QuoteMode::AllNonNull));
    }

    #[test]
    fn test_mongodb_csv_format() {
        let f = CsvFormat::mongodb_csv();
        assert_eq!(f.delimiter(), ",");
        assert_eq!(f.escape_char(), Some('"'));
        assert_eq!(f.quote_char(), Some('"'));
        assert_eq!(f.quote_mode(), Some(QuoteMode::Minimal));
    }

    #[test]
    fn test_mongodb_tsv_format() {
        let f = CsvFormat::mongodb_tsv();
        assert_eq!(f.delimiter(), "\t");
        assert_eq!(f.escape_char(), Some('"'));
        assert_eq!(f.quote_char(), Some('"'));
        assert_eq!(f.quote_mode(), Some(QuoteMode::Minimal));
        assert_eq!(f.skip_header_record(), false);
    }

    #[test]
    fn test_informix_unload_format() {
        let f = CsvFormat::informix_unload();
        assert_eq!(f.delimiter(), "|");
        assert_eq!(f.escape_char(), Some('\\'));
        assert_eq!(f.quote_char(), Some('"'));
        assert_eq!(f.record_separator(), "\n");
    }

    #[test]
    fn test_informix_unload_csv_format() {
        let f = CsvFormat::informix_unload_csv();
        assert_eq!(f.delimiter(), ",");
        assert_eq!(f.quote_char(), Some('"'));
        assert_eq!(f.record_separator(), "\n");
        assert_eq!(f.escape_char(), None);
    }

    #[test]
    fn test_postgresql_csv_format() {
        let f = CsvFormat::postgresql_csv();
        assert_eq!(f.delimiter(), ",");
        assert_eq!(f.escape_char(), None);
        assert_eq!(f.ignore_empty_lines(), false);
        assert_eq!(f.quote_char(), Some('"'));
        assert_eq!(f.record_separator(), "\n");
        assert_eq!(f.null_string(), Some(""));
        assert_eq!(f.quote_mode(), Some(QuoteMode::AllNonNull));
    }

    #[test]
    fn test_postgresql_text_format() {
        let f = CsvFormat::postgresql_text();
        assert_eq!(f.delimiter(), "\t");
        assert_eq!(f.escape_char(), Some('\\'));
        assert_eq!(f.ignore_empty_lines(), false);
        assert_eq!(f.quote_char(), None);
        assert_eq!(f.record_separator(), "\n");
        assert_eq!(f.null_string(), Some("\\N"));
        assert_eq!(f.quote_mode(), Some(QuoteMode::AllNonNull));
    }

    #[test]
    fn test_validate_quote_delimiter_collision() {
        let result = Builder::new()
            .set_delimiter(",")
            .set_quote(Some(','))
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_none_mode_no_escape() {
        let result = Builder::new()
            .set_quote(None)
            .set_escape(None)
            .set_quote_mode(Some(QuoteMode::None))
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_ok() {
        let result = Builder::new()
            .set_quote(None)
            .set_escape(Some('\\'))
            .set_quote_mode(Some(QuoteMode::None))
            .build();
        assert!(result.is_ok());
    }

    #[test]
    fn test_quote_value_minimal_plain() {
        let f = CsvFormat::default_format();
        assert_eq!(f.quote_value("hello").unwrap(), "hello");
    }

    #[test]
    fn test_quote_value_minimal_needs_quote() {
        let f = CsvFormat::default_format();
        // Contains delimiter -> needs quoting
        assert_eq!(f.quote_value("hel,lo").unwrap(), "\"hel,lo\"");
    }

    #[test]
    fn test_quote_value_minimal_contains_quote() {
        let f = CsvFormat::default_format();
        assert_eq!(f.quote_value("say \"hi\"").unwrap(), "\"say \"\"hi\"\"\"");
    }

    #[test]
    fn test_quote_value_all_mode() {
        let f = Builder::new()
            .set_quote_mode(Some(QuoteMode::All))
            .build()
            .unwrap();
        assert_eq!(f.quote_value("hello").unwrap(), "\"hello\"");
    }

    #[test]
    fn test_print_record() {
        let f = CsvFormat::default_format();
        let mut out = String::new();
        f.print_record(&mut out, &[Some("a"), Some("b"), Some("c")]).unwrap();
        assert_eq!(out, "a,b,c\r\n");
    }

    #[test]
    fn test_print_record_with_quotes() {
        let f = CsvFormat::default_format();
        let mut out = String::new();
        f.print_record(&mut out, &[Some("a,b"), Some("c")]).unwrap();
        assert_eq!(out, "\"a,b\",c\r\n");
    }

    #[test]
    fn test_println() {
        let f = CsvFormat::default_format();
        let mut out = String::new();
        f.println(&mut out).unwrap();
        assert_eq!(out, "\r\n");
    }

    #[test]
    fn test_builder_chain() {
        let f = Builder::new()
            .set_delimiter("\t")
            .set_quote(Some('"'))
            .set_ignore_empty_lines(false)
            .set_null_string(Some("NULL".to_string()))
            .build()
            .unwrap();
        assert_eq!(f.delimiter(), "\t");
        assert_eq!(f.quote_char(), Some('"'));
        assert_eq!(f.ignore_empty_lines(), false);
        assert_eq!(f.null_string(), Some("NULL"));
    }

    #[test]
    fn test_format_method() {
        let f = CsvFormat::default_format();
        let result = f.format(&[Some("a"), Some("b,c"), Some("d")]).unwrap();
        assert_eq!(result, "a,\"b,c\",d");
    }

    #[test]
    fn test_null_value_default() {
        // null_string is None -> null prints as empty string
        let f = CsvFormat::default_format();
        let mut out = String::new();
        f.print_value(None, &mut out, true).unwrap();
        assert_eq!(out, "");
    }

    #[test]
    fn test_minimal_empty_at_start_of_record() {
        // Empty string at start of record should be quoted
        let f = CsvFormat::default_format();
        let mut out = String::new();
        f.print_value(Some(""), &mut out, true).unwrap();
        assert_eq!(out, "\"\"");
    }

    #[test]
    fn test_minimal_empty_not_at_start() {
        // Empty string not at start of record should not be quoted
        let f = CsvFormat::default_format();
        let mut out = String::new();
        out.push_str("a");
        f.print_value(Some(""), &mut out, false).unwrap();
        assert_eq!(out, "a,");
    }

    #[test]
    fn test_validate_duplicate_header_disallow() {
        let result = Builder::new()
            .set_header(Some(vec!["a".to_string(), "b".to_string(), "a".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::Disallow)
            .build();
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_duplicate_header_allow_all() {
        let result = Builder::new()
            .set_header(Some(vec!["a".to_string(), "b".to_string(), "a".to_string()]))
            .set_duplicate_header_mode(DuplicateHeaderMode::AllowAll)
            .build();
        assert!(result.is_ok());
    }

    #[test]
    fn test_escape_mode_mysql_like() {
        let f = CsvFormat::mysql();
        let mut out = String::new();
        // MySQL: no quote char, escape with backslash
        // tab in data should be escaped
        f.print_value(Some("a\tb"), &mut out, true).unwrap();
        assert_eq!(out, "a\\\tb");
    }

    #[test]
    fn test_trailing_delimiter() {
        let f = Builder::new()
            .set_trailing_delimiter(true)
            .build()
            .unwrap();
        let mut out = String::new();
        f.println(&mut out).unwrap();
        assert_eq!(out, ",\r\n");
    }
}
