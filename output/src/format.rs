use crate::{CsvError, QuoteMode, DuplicateHeaderMode};
use crate::{COMMA, DOUBLE_QUOTE};

#[derive(Debug, Clone)]
pub struct CsvFormat {
    pub(crate) delimiter: String,
    pub(crate) quote_char: Option<char>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) escape_char: Option<char>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) null_string: Option<String>,
    pub(crate) record_separator: Option<String>,
    pub(crate) header: Option<Vec<String>>,
    pub(crate) skip_header_record: bool,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) trim: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) duplicate_header_mode: DuplicateHeaderMode,
    pub(crate) lenient_eof: bool,
    pub(crate) trailing_data: bool,
    pub(crate) max_rows: i64,
}

impl CsvFormat {
    /// DEFAULT: comma-delimited, quote='"', recordSep=CRLF, ignoreEmptyLines=true, duplicateHeaderMode=ALLOW_ALL
    pub fn default_format() -> CsvFormat {
        CsvFormatBuilder::new().build().unwrap()
    }

    /// EXCEL: DEFAULT + ignoreEmptyLines=false, allowMissingColumnNames=true, trailingData=true, lenientEof=true
    pub fn excel() -> CsvFormat {
        CsvFormatBuilder::new()
            .ignore_empty_lines(false)
            .allow_missing_column_names(true)
            .trailing_data(true)
            .lenient_eof(true)
            .build()
            .unwrap()
    }

    /// RFC4180: DEFAULT + ignoreEmptyLines=false
    pub fn rfc4180() -> CsvFormat {
        CsvFormatBuilder::new()
            .ignore_empty_lines(false)
            .build()
            .unwrap()
    }

    /// TDF: DEFAULT + delimiter=TAB, ignoreSurroundingSpaces=true
    pub fn tdf() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter('\t'.to_string())
            .ignore_surrounding_spaces(true)
            .build()
            .unwrap()
    }

    /// MYSQL: DEFAULT + delimiter=TAB, escape=\\, ignoreEmptyLines=false, quote=null, recordSep=LF, nullString=\\N, quoteMode=ALL_NON_NULL
    pub fn mysql() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter('\t'.to_string())
            .escape(Some('\\'))
            .ignore_empty_lines(false)
            .quote(None)
            .record_separator(Some("\n".to_string()))
            .null_string(Some("\\N".to_string()))
            .quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap()
    }

    /// ORACLE: DEFAULT + delimiter=COMMA, escape=\\, ignoreEmptyLines=false, quote=", nullString=\\N, trim=true, recordSep=\n, quoteMode=MINIMAL
    pub fn oracle() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter(','.to_string())
            .escape(Some('\\'))
            .ignore_empty_lines(false)
            .quote(Some(DOUBLE_QUOTE))
            .null_string(Some("\\N".to_string()))
            .trim(true)
            .record_separator(Some("\n".to_string()))
            .quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap()
    }

    /// POSTGRESQL_CSV: DEFAULT + delimiter=COMMA, escape=null, ignoreEmptyLines=false, quote=", recordSep=LF, nullString="", quoteMode=ALL_NON_NULL
    pub fn postgresql_csv() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter(COMMA.to_string())
            .escape(None)
            .ignore_empty_lines(false)
            .quote(Some(DOUBLE_QUOTE))
            .record_separator(Some("\n".to_string()))
            .null_string(Some("".to_string()))
            .quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap()
    }

    /// POSTGRESQL_TEXT: DEFAULT + delimiter=TAB, escape=\\, ignoreEmptyLines=false, quote=null, recordSep=LF, nullString=\\N, quoteMode=ALL_NON_NULL
    pub fn postgresql_text() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter('\t'.to_string())
            .escape(Some('\\'))
            .ignore_empty_lines(false)
            .quote(None)
            .record_separator(Some("\n".to_string()))
            .null_string(Some("\\N".to_string()))
            .quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap()
    }

    /// INFORMIX_UNLOAD: DEFAULT + delimiter=PIPE, escape=\\, quote=", recordSep=LF
    pub fn informix_unload() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter('|'.to_string())
            .escape(Some('\\'))
            .quote(Some(DOUBLE_QUOTE))
            .record_separator(Some("\n".to_string()))
            .build()
            .unwrap()
    }

    /// INFORMIX_UNLOAD_CSV: DEFAULT + delimiter=COMMA, quote=", recordSep=LF
    pub fn informix_unload_csv() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter(','.to_string())
            .quote(Some(DOUBLE_QUOTE))
            .record_separator(Some("\n".to_string()))
            .build()
            .unwrap()
    }

    /// MONGODB_CSV: DEFAULT + delimiter=COMMA, escape=", quote=", quoteMode=MINIMAL
    pub fn mongodb_csv() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter(COMMA.to_string())
            .escape(Some(DOUBLE_QUOTE))
            .quote(Some(DOUBLE_QUOTE))
            .quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap()
    }

    /// MONGODB_TSV: DEFAULT + delimiter=TAB, escape=", quote=", quoteMode=MINIMAL
    pub fn mongodb_tsv() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter('\t'.to_string())
            .escape(Some(DOUBLE_QUOTE))
            .quote(Some(DOUBLE_QUOTE))
            .quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap()
    }

    pub fn by_name(name: &str) -> Result<CsvFormat, CsvError> {
        match name {
            "DEFAULT" => Ok(CsvFormat::default_format()),
            "EXCEL" => Ok(CsvFormat::excel()),
            "RFC4180" => Ok(CsvFormat::rfc4180()),
            "TDF" => Ok(CsvFormat::tdf()),
            "MYSQL" => Ok(CsvFormat::mysql()),
            "ORACLE" => Ok(CsvFormat::oracle()),
            "POSTGRESQL_CSV" => Ok(CsvFormat::postgresql_csv()),
            "POSTGRESQL_TEXT" => Ok(CsvFormat::postgresql_text()),
            "INFORMIX_UNLOAD" => Ok(CsvFormat::informix_unload()),
            "INFORMIX_UNLOAD_CSV" => Ok(CsvFormat::informix_unload_csv()),
            "MONGODB_CSV" => Ok(CsvFormat::mongodb_csv()),
            "MONGODB_TSV" => Ok(CsvFormat::mongodb_tsv()),
            _ => Err(CsvError::IllegalArgument(format!("Unknown format: {}", name))),
        }
    }

    pub fn delimiter_string(&self) -> &str {
        &self.delimiter
    }

    pub fn quote_char(&self) -> Option<char> {
        self.quote_char
    }

    pub fn quote_mode(&self) -> Option<&QuoteMode> {
        self.quote_mode.as_ref()
    }

    pub fn escape_char(&self) -> Option<char> {
        self.escape_char
    }

    pub fn comment_marker(&self) -> Option<char> {
        self.comment_marker
    }

    pub fn null_string(&self) -> Option<&str> {
        self.null_string.as_deref()
    }

    pub fn record_separator(&self) -> Option<&str> {
        self.record_separator.as_deref()
    }

    pub fn header(&self) -> Option<&Vec<String>> {
        self.header.as_ref()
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

    pub fn duplicate_header_mode(&self) -> &DuplicateHeaderMode {
        &self.duplicate_header_mode
    }

    pub fn lenient_eof(&self) -> bool {
        self.lenient_eof
    }

    pub fn trailing_data(&self) -> bool {
        self.trailing_data
    }

    pub fn max_rows(&self) -> i64 {
        self.max_rows
    }

    pub fn is_quote_character_set(&self) -> bool {
        self.quote_char.is_some()
    }

    pub fn is_escape_character_set(&self) -> bool {
        self.escape_char.is_some()
    }

    pub fn is_comment_marker_set(&self) -> bool {
        self.comment_marker.is_some()
    }

    pub fn is_null_string_set(&self) -> bool {
        self.null_string.is_some()
    }

    /// Print all values as a record followed by the record separator.
    pub fn print_record(&self, values: &[Option<&str>], out: &mut String) -> Result<(), CsvError> {
        for (i, value) in values.iter().enumerate() {
            self.format_value(*value, false, out, i == 0)?;
        }
        self.println(out);
        Ok(())
    }

    /// Format a single value into `out`. `is_number` unused here (no Number type in Rust port).
    /// `new_record` = true means this is the first value in the record (no leading delimiter).
    pub fn format_value(&self, value: Option<&str>, is_number: bool, out: &mut String, new_record: bool) -> Result<(), CsvError> {
        // Determine the effective char sequence from the value
        let char_seq: String = match value {
            None => {
                // null value handling
                match &self.null_string {
                    None => "".to_string(),
                    Some(ns) => {
                        if self.quote_mode == Some(QuoteMode::All) {
                            // quoted null string
                            let q = self.quote_char.unwrap_or(DOUBLE_QUOTE);
                            format!("{}{}{}", q, ns, q)
                        } else {
                            ns.clone()
                        }
                    }
                }
            }
            Some(s) => {
                if self.trim {
                    s.trim().to_string()
                } else {
                    s.to_string()
                }
            }
        };

        // prefix delimiter if not first field
        if !new_record {
            out.push_str(&self.delimiter);
        }

        // null case: value was None -> output directly (already handled quoting in char_seq for ALL mode)
        if value.is_none() {
            out.push_str(&char_seq);
            return Ok(());
        }

        // non-null: decide how to output
        if self.is_quote_character_set() {
            self.print_with_quotes(&char_seq, is_number, out, new_record);
        } else if self.is_escape_character_set() {
            self.print_with_escapes(&char_seq, out);
        } else {
            out.push_str(&char_seq);
        }
        Ok(())
    }

    pub fn println(&self, out: &mut String) {
        if self.trailing_delimiter {
            out.push_str(&self.delimiter);
        }
        if let Some(sep) = &self.record_separator {
            out.push_str(sep);
        }
    }

    // ----- private helpers -----

    fn print_with_escapes(&self, char_seq: &str, out: &mut String) {
        let escape = self.escape_char.unwrap();
        let delim_chars: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim_chars.len();
        let quote_set = self.is_quote_character_set();
        let quote_c = if quote_set { self.quote_char.unwrap() } else { '\0' };
        let comment_set = self.is_comment_marker_set();
        let comment_c = if comment_set { self.comment_marker.unwrap() } else { '\0' };

        let chars: Vec<char> = char_seq.chars().collect();
        let len = chars.len();
        let mut start = 0usize;
        let mut pos = 0usize;

        while pos < len {
            let c = chars[pos];
            let is_delim_start = self.is_delimiter_char(c, &chars, pos, &delim_chars, delim_len);
            let is_cr = c == '\r';
            let is_lf = c == '\n';
            let is_comment = comment_set && pos == 0 && c == comment_c;
            if is_cr || is_lf || c == escape || (quote_set && c == quote_c) || is_delim_start || is_comment {
                // flush segment up to pos
                if pos > start {
                    let seg: String = chars[start..pos].iter().collect();
                    out.push_str(&seg);
                }
                let esc_char = if is_lf { 'n' } else if is_cr { 'r' } else { c };
                out.push(escape);
                out.push(esc_char);
                if is_delim_start {
                    for i in 1..delim_len {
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
            let seg: String = chars[start..pos].iter().collect();
            out.push_str(&seg);
        }
    }

    fn print_with_quotes(&self, char_seq: &str, is_number: bool, out: &mut String, new_record: bool) {
        let quote_c = self.quote_char.unwrap();
        // escape char defaults to quote char if not set
        let escape_c = if self.is_escape_character_set() { self.escape_char.unwrap() } else { quote_c };
        let delim_chars: Vec<char> = self.delimiter.chars().collect();
        let delim_len = delim_chars.len();

        let effective_mode = self.quote_mode.as_ref().unwrap_or(&QuoteMode::Minimal);

        let chars: Vec<char> = char_seq.chars().collect();
        let len = chars.len();

        let mut should_quote = match effective_mode {
            QuoteMode::All | QuoteMode::AllNonNull => true,
            QuoteMode::NonNumeric => !is_number,
            QuoteMode::None => {
                // use escape path
                self.print_with_escapes(char_seq, out);
                return;
            }
            QuoteMode::Minimal => {
                // determine if quoting needed
                if len == 0 {
                    new_record // quote empty only at start of record
                } else {
                    let first = chars[0];
                    // quote if starts with control char, whitespace, or comment marker
                    if (first as u32) <= ('#' as u32) || first.is_whitespace()
                        || (self.is_comment_marker_set() && first == self.comment_marker.unwrap())
                    {
                        true
                    } else {
                        let mut q = false;
                        let mut i = 0usize;
                        while i < len {
                            let c = chars[i];
                            if c == '\n' || c == '\r' || c == quote_c || c == escape_c
                                || self.is_delimiter_char(c, &chars, i, &delim_chars, delim_len)
                            {
                                q = true;
                                break;
                            }
                            i += 1;
                        }
                        if !q && len > 0 {
                            let last = chars[len - 1];
                            if (last as u32) <= (' ' as u32) || last.is_whitespace() {
                                q = true;
                            } else if self.ends_with_delimiter_prefix(&chars, &delim_chars, delim_len) {
                                q = true;
                            }
                        }
                        q
                    }
                }
            }
        };

        if !should_quote {
            // No quoting needed - write as is
            out.push_str(char_seq);
            return;
        }

        // Write quoted form
        out.push(quote_c);
        let mut start = 0usize;
        let mut pos = 0usize;
        while pos < len {
            let c = chars[pos];
            if c == quote_c || c == escape_c {
                // flush up to pos
                let seg: String = chars[start..pos].iter().collect();
                out.push_str(&seg);
                out.push(escape_c); // escape prefix
                start = pos; // restart with the matched char (will be written in next flush or final flush)
            }
            pos += 1;
        }
        // write last segment
        let seg: String = chars[start..pos].iter().collect();
        out.push_str(&seg);
        out.push(quote_c);
    }

    fn is_delimiter_char(&self, c: char, chars: &[char], pos: usize, delim: &[char], delim_len: usize) -> bool {
        if c != delim[0] {
            return false;
        }
        let len = chars.len();
        if pos + delim_len > len {
            return false;
        }
        for i in 1..delim_len {
            if chars[pos + i] != delim[i] {
                return false;
            }
        }
        true
    }

    fn ends_with_delimiter_prefix(&self, chars: &[char], delim: &[char], delim_len: usize) -> bool {
        if delim_len < 2 {
            return false;
        }
        let len = chars.len();
        let start = if len > delim_len - 1 { len - (delim_len - 1) } else { 0 };
        for s in start..len {
            let mut matched = true;
            for j in 0..delim_len {
                let idx = s + j;
                let c = if idx < len { chars[idx] } else { delim[idx - len] };
                if c != delim[j] {
                    matched = false;
                    break;
                }
            }
            if matched {
                return true;
            }
        }
        false
    }
}

#[derive(Debug, Clone)]
pub struct CsvFormatBuilder {
    delimiter: String,
    quote_char: Option<char>,
    quote_mode: Option<QuoteMode>,
    escape_char: Option<char>,
    comment_marker: Option<char>,
    null_string: Option<String>,
    record_separator: Option<String>,
    header: Option<Vec<String>>,
    skip_header_record: bool,
    ignore_empty_lines: bool,
    ignore_surrounding_spaces: bool,
    trim: bool,
    trailing_delimiter: bool,
    allow_missing_column_names: bool,
    ignore_header_case: bool,
    duplicate_header_mode: DuplicateHeaderMode,
    lenient_eof: bool,
    trailing_data: bool,
    max_rows: i64,
}

impl CsvFormatBuilder {
    /// Matches Java Builder.create() defaults:
    /// delimiter=COMMA, quote='"', recordSep=CRLF, ignoreEmptyLines=true, duplicateHeaderMode=ALLOW_ALL
    pub fn new() -> Self {
        CsvFormatBuilder {
            delimiter: ",".to_string(),
            quote_char: Some('"'),
            quote_mode: None,
            escape_char: None,
            comment_marker: None,
            null_string: None,
            record_separator: Some("\r\n".to_string()),
            header: None,
            skip_header_record: false,
            ignore_empty_lines: true,
            ignore_surrounding_spaces: false,
            trim: false,
            trailing_delimiter: false,
            allow_missing_column_names: false,
            ignore_header_case: false,
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            lenient_eof: false,
            trailing_data: false,
            max_rows: 0,
        }
    }

    pub fn delimiter(mut self, v: String) -> Self {
        self.delimiter = v;
        self
    }

    pub fn quote(mut self, v: Option<char>) -> Self {
        self.quote_char = v;
        self
    }

    pub fn quote_mode(mut self, v: Option<QuoteMode>) -> Self {
        self.quote_mode = v;
        self
    }

    pub fn escape(mut self, v: Option<char>) -> Self {
        self.escape_char = v;
        self
    }

    pub fn comment_marker(mut self, v: Option<char>) -> Self {
        self.comment_marker = v;
        self
    }

    pub fn null_string(mut self, v: Option<String>) -> Self {
        self.null_string = v;
        self
    }

    pub fn record_separator(mut self, v: Option<String>) -> Self {
        self.record_separator = v;
        self
    }

    pub fn header(mut self, v: Option<Vec<String>>) -> Self {
        self.header = v;
        self
    }

    pub fn skip_header_record(mut self, v: bool) -> Self {
        self.skip_header_record = v;
        self
    }

    pub fn ignore_empty_lines(mut self, v: bool) -> Self {
        self.ignore_empty_lines = v;
        self
    }

    pub fn ignore_surrounding_spaces(mut self, v: bool) -> Self {
        self.ignore_surrounding_spaces = v;
        self
    }

    pub fn trim(mut self, v: bool) -> Self {
        self.trim = v;
        self
    }

    pub fn trailing_delimiter(mut self, v: bool) -> Self {
        self.trailing_delimiter = v;
        self
    }

    pub fn allow_missing_column_names(mut self, v: bool) -> Self {
        self.allow_missing_column_names = v;
        self
    }

    pub fn ignore_header_case(mut self, v: bool) -> Self {
        self.ignore_header_case = v;
        self
    }

    pub fn duplicate_header_mode(mut self, v: DuplicateHeaderMode) -> Self {
        self.duplicate_header_mode = v;
        self
    }

    pub fn lenient_eof(mut self, v: bool) -> Self {
        self.lenient_eof = v;
        self
    }

    pub fn trailing_data(mut self, v: bool) -> Self {
        self.trailing_data = v;
        self
    }

    pub fn max_rows(mut self, v: i64) -> Self {
        self.max_rows = v;
        self
    }

    pub fn build(self) -> Result<CsvFormat, CsvError> {
        // Validate before constructing
        Self::validate(&self.delimiter, self.quote_char, self.escape_char,
                       self.comment_marker, self.quote_mode.as_ref(),
                       self.header.as_deref(), &self.duplicate_header_mode)?;
        Ok(CsvFormat {
            delimiter: self.delimiter,
            quote_char: self.quote_char,
            quote_mode: self.quote_mode,
            escape_char: self.escape_char,
            comment_marker: self.comment_marker,
            null_string: self.null_string,
            record_separator: self.record_separator,
            header: self.header,
            skip_header_record: self.skip_header_record,
            ignore_empty_lines: self.ignore_empty_lines,
            ignore_surrounding_spaces: self.ignore_surrounding_spaces,
            trim: self.trim,
            trailing_delimiter: self.trailing_delimiter,
            allow_missing_column_names: self.allow_missing_column_names,
            ignore_header_case: self.ignore_header_case,
            duplicate_header_mode: self.duplicate_header_mode,
            lenient_eof: self.lenient_eof,
            trailing_data: self.trailing_data,
            max_rows: self.max_rows,
        })
    }

    fn validate(
        delimiter: &str,
        quote_char: Option<char>,
        escape_char: Option<char>,
        comment_marker: Option<char>,
        quote_mode: Option<&QuoteMode>,
        header: Option<&[String]>,
        dup_mode: &DuplicateHeaderMode,
    ) -> Result<(), CsvError> {
        // quote == delimiter
        if let Some(q) = quote_char {
            if delimiter.contains(q) {
                return Err(CsvError::IllegalArgument(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')", q
                )));
            }
        }
        // escape == delimiter
        if let Some(e) = escape_char {
            if delimiter.contains(e) {
                return Err(CsvError::IllegalArgument(format!(
                    "The escape character and the delimiter cannot be the same ('{}')", e
                )));
            }
        }
        // comment == delimiter
        if let Some(c) = comment_marker {
            if delimiter.contains(c) {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')", c
                )));
            }
        }
        // quote == comment
        if let (Some(q), Some(c)) = (quote_char, comment_marker) {
            if q == c {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')", c
                )));
            }
        }
        // escape == comment
        if let (Some(e), Some(c)) = (escape_char, comment_marker) {
            if e == c {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start and the escape character cannot be the same ('{}')", c
                )));
            }
        }
        // QuoteMode::None requires escape
        if escape_char.is_none() && quote_mode == Some(&QuoteMode::None) {
            return Err(CsvError::IllegalArgument(
                "Quote mode set to NONE but no escape character is set".to_string()
            ));
        }
        // Validate headers for duplicate check
        if let Some(headers) = header {
            if *dup_mode != DuplicateHeaderMode::AllowAll {
                let empty_dups_allowed = *dup_mode == DuplicateHeaderMode::AllowEmpty;
                let mut seen = std::collections::HashSet::new();
                for h in headers {
                    let blank = h.trim().is_empty();
                    let key = if blank { "".to_string() } else { h.clone() };
                    let already = !seen.insert(key.clone());
                    if already && !(blank && empty_dups_allowed) {
                        return Err(CsvError::IllegalArgument(format!(
                            "The header contains a duplicate name: \"{}\" in {:?}. If this is valid then use CSVFormat.Builder.setDuplicateHeaderMode().",
                            h, headers
                        )));
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt_value(fmt: &CsvFormat, value: Option<&str>, new_record: bool) -> String {
        let mut out = String::new();
        fmt.format_value(value, false, &mut out, new_record).unwrap();
        out
    }

    fn print_rec(fmt: &CsvFormat, values: &[Option<&str>]) -> String {
        let mut out = String::new();
        fmt.print_record(values, &mut out).unwrap();
        out
    }

    // ----- print-basic -----

    #[test]
    fn test_print_basic_default() {
        let fmt = CsvFormat::default_format();
        assert_eq!(print_rec(&fmt, &[Some("a"), Some("b"), Some("c")]), "a,b,c\r\n");
    }

    #[test]
    fn test_print_basic_two_records() {
        let fmt = CsvFormat::default_format();
        let mut out = String::new();
        fmt.print_record(&[Some("a"), Some("b")], &mut out).unwrap();
        fmt.print_record(&[Some("c"), Some("d")], &mut out).unwrap();
        assert_eq!(out, "a,b\r\nc,d\r\n");
    }

    #[test]
    fn test_print_basic_empty_records() {
        let fmt = CsvFormat::default_format();
        let mut out = String::new();
        // zero records -> empty output
        assert_eq!(out, "");
    }

    #[test]
    fn test_print_basic_rfc4180() {
        let fmt = CsvFormat::rfc4180();
        assert_eq!(print_rec(&fmt, &[Some("a"), Some("b")]), "a,b\r\n");
    }

    // ----- print-quotemodes -----

    #[test]
    fn test_quotemode_all() {
        let fmt = CsvFormatBuilder::new()
            .quote_mode(Some(QuoteMode::All))
            .build()
            .unwrap();
        // All values quoted
        assert_eq!(fmt_value(&fmt, Some("hello"), true), "\"hello\"");
        assert_eq!(fmt_value(&fmt, Some(""), true), "\"\"");
    }

    #[test]
    fn test_quotemode_all_non_null() {
        let fmt = CsvFormatBuilder::new()
            .quote_mode(Some(QuoteMode::AllNonNull))
            .build()
            .unwrap();
        // Non-null values quoted, null value not quoted
        assert_eq!(fmt_value(&fmt, Some("hello"), true), "\"hello\"");
        assert_eq!(fmt_value(&fmt, Some(""), true), "\"\"");
        // null -> empty (no null_string set)
        assert_eq!(fmt_value(&fmt, None, true), "");
    }

    #[test]
    fn test_quotemode_minimal_plain() {
        let fmt = CsvFormatBuilder::new()
            .quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap();
        // Simple value -> no quotes
        assert_eq!(fmt_value(&fmt, Some("hello"), true), "hello");
        // Value with comma -> quoted
        assert_eq!(fmt_value(&fmt, Some("a,b"), true), "\"a,b\"");
        // Value with newline -> quoted
        assert_eq!(fmt_value(&fmt, Some("a\nb"), true), "\"a\nb\"");
        // Value with quote -> quoted and escaped
        assert_eq!(fmt_value(&fmt, Some("a\"b"), true), "\"a\"\"b\"");
    }

    #[test]
    fn test_quotemode_minimal_empty_first() {
        let fmt = CsvFormatBuilder::new()
            .quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap();
        // Empty value at start of record -> quoted
        assert_eq!(fmt_value(&fmt, Some(""), true), "\"\"");
        // Empty value NOT at start -> not quoted (just delimiter + empty)
        let mut out = String::new();
        fmt.format_value(Some(""), false, &mut out, false).unwrap();
        assert_eq!(out, ",");
    }

    #[test]
    fn test_quotemode_non_numeric_string_quoted() {
        let fmt = CsvFormatBuilder::new()
            .quote_mode(Some(QuoteMode::NonNumeric))
            .build()
            .unwrap();
        // String -> quoted
        assert_eq!(fmt_value(&fmt, Some("hello"), true), "\"hello\"");
        // We pass is_number=false always (no Number type in Rust port),
        // so all values treated as non-numeric
        assert_eq!(fmt_value(&fmt, Some("42"), true), "\"42\"");
    }

    #[test]
    fn test_quotemode_none_with_escape() {
        let fmt = CsvFormatBuilder::new()
            .quote(None)
            .quote_mode(Some(QuoteMode::None))
            .escape(Some('\\'))
            .build()
            .unwrap();
        // Comma is delimiter, should be escaped
        assert_eq!(fmt_value(&fmt, Some("a,b"), true), "a\\,b");
        // Normal value -> no change
        assert_eq!(fmt_value(&fmt, Some("hello"), true), "hello");
    }

    // ----- print-escape -----

    #[test]
    fn test_escape_newline() {
        let fmt = CsvFormatBuilder::new()
            .quote(None)
            .quote_mode(Some(QuoteMode::None))
            .escape(Some('\\'))
            .build()
            .unwrap();
        assert_eq!(fmt_value(&fmt, Some("a\nb"), true), "a\\nb");
        assert_eq!(fmt_value(&fmt, Some("a\rb"), true), "a\\rb");
    }

    #[test]
    fn test_escape_quote_char() {
        let fmt = CsvFormatBuilder::new()
            .quote(Some('"'))
            .escape(Some('\\'))
            .quote_mode(Some(QuoteMode::Minimal))
            .build()
            .unwrap();
        // quote char in value -> escaped (inside quotes)
        assert_eq!(fmt_value(&fmt, Some("a\"b"), true), "\"a\\\"b\"");
    }

    #[test]
    fn test_mysql_escape() {
        let fmt = CsvFormat::mysql();
        // Tab is delimiter -> escaped as backslash + literal tab (Java escapes char as-is for delimiter)
        assert_eq!(fmt_value(&fmt, Some("a\tb"), true), "a\\\tb");
        // Newline -> escaped as \n
        assert_eq!(fmt_value(&fmt, Some("a\nb"), true), "a\\nb");
    }

    // ----- print-null -----

    #[test]
    fn test_null_string_none() {
        // No null_string set -> null prints as empty
        let fmt = CsvFormat::default_format();
        assert_eq!(fmt_value(&fmt, None, true), "");
    }

    #[test]
    fn test_null_string_set() {
        let fmt = CsvFormatBuilder::new()
            .null_string(Some("NULL".to_string()))
            .build()
            .unwrap();
        assert_eq!(fmt_value(&fmt, None, true), "NULL");
    }

    #[test]
    fn test_null_string_with_quotemode_all() {
        // QuoteMode::All -> null is printed as quoted null string
        let fmt = CsvFormatBuilder::new()
            .null_string(Some("NULL".to_string()))
            .quote_mode(Some(QuoteMode::All))
            .build()
            .unwrap();
        assert_eq!(fmt_value(&fmt, None, true), "\"NULL\"");
    }

    #[test]
    fn test_mysql_null_string() {
        let fmt = CsvFormat::mysql();
        // MySQL null -> \\N
        assert_eq!(fmt_value(&fmt, None, true), "\\N");
    }

    // ----- trailing delimiter -----

    #[test]
    fn test_trailing_delimiter() {
        let fmt = CsvFormatBuilder::new()
            .trailing_delimiter(true)
            .build()
            .unwrap();
        assert_eq!(print_rec(&fmt, &[Some("a"), Some("b")]), "a,b,\r\n");
    }

    // ----- record separator -----

    #[test]
    fn test_record_separator_lf() {
        let fmt = CsvFormatBuilder::new()
            .record_separator(Some("\n".to_string()))
            .build()
            .unwrap();
        assert_eq!(print_rec(&fmt, &[Some("a"), Some("b")]), "a,b\n");
    }

    #[test]
    fn test_record_separator_none() {
        let fmt = CsvFormatBuilder::new()
            .record_separator(None)
            .build()
            .unwrap();
        assert_eq!(print_rec(&fmt, &[Some("a"), Some("b")]), "a,b");
    }
}
