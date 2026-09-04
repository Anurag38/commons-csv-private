/// Port of CSVFormat.java
use crate::constants::*;
use crate::error::CsvError;
use crate::quote_mode::QuoteMode;
use std::collections::HashSet;
use std::fmt;

/// Specifies the format of a CSV file.
#[derive(Clone, Debug)]
pub struct CSVFormat {
    pub(crate) delimiter: char,
    pub(crate) quote_character: Option<char>,
    pub(crate) quote_mode: Option<QuoteMode>,
    pub(crate) comment_marker: Option<char>,
    pub(crate) escape_character: Option<char>,
    pub(crate) ignore_surrounding_spaces: bool,
    pub(crate) allow_missing_column_names: bool,
    pub(crate) ignore_empty_lines: bool,
    pub(crate) record_separator: Option<String>,
    pub(crate) null_string: Option<String>,
    pub(crate) header_comments: Option<Vec<String>>,
    pub(crate) header: Option<Vec<String>>,
    pub(crate) skip_header_record: bool,
    pub(crate) ignore_header_case: bool,
    pub(crate) trailing_delimiter: bool,
    pub(crate) trim: bool,
    pub(crate) mutable_records: bool,
    pub(crate) auto_flush: bool,
}

fn is_line_break(c: char) -> bool {
    c == LF || c == CR
}

impl CSVFormat {
    /// Internal constructor
    #[allow(clippy::too_many_arguments)]
    fn new(
        delimiter: char,
        quote_character: Option<char>,
        quote_mode: Option<QuoteMode>,
        comment_marker: Option<char>,
        escape_character: Option<char>,
        ignore_surrounding_spaces: bool,
        ignore_empty_lines: bool,
        record_separator: Option<String>,
        null_string: Option<String>,
        header_comments: Option<Vec<String>>,
        header: Option<Vec<String>>,
        skip_header_record: bool,
        allow_missing_column_names: bool,
        ignore_header_case: bool,
        trim: bool,
        trailing_delimiter: bool,
        auto_flush: bool,
        mutable_records: bool,
    ) -> Result<Self, CsvError> {
        let fmt = CSVFormat {
            delimiter,
            quote_character,
            quote_mode,
            comment_marker,
            escape_character,
            ignore_surrounding_spaces,
            allow_missing_column_names,
            ignore_empty_lines,
            record_separator,
            null_string,
            header_comments,
            header,
            skip_header_record,
            ignore_header_case,
            trailing_delimiter,
            trim,
            mutable_records,
            auto_flush,
        };
        fmt.validate()?;
        Ok(fmt)
    }

    /// Panics on validation error (for predefined formats which are known-valid).
    #[allow(clippy::too_many_arguments)]
    fn new_unchecked(
        delimiter: char,
        quote_character: Option<char>,
        quote_mode: Option<QuoteMode>,
        comment_marker: Option<char>,
        escape_character: Option<char>,
        ignore_surrounding_spaces: bool,
        ignore_empty_lines: bool,
        record_separator: Option<String>,
        null_string: Option<String>,
        header_comments: Option<Vec<String>>,
        header: Option<Vec<String>>,
        skip_header_record: bool,
        allow_missing_column_names: bool,
        ignore_header_case: bool,
        trim: bool,
        trailing_delimiter: bool,
        auto_flush: bool,
        mutable_records: bool,
    ) -> Self {
        Self::new(
            delimiter, quote_character, quote_mode, comment_marker, escape_character,
            ignore_surrounding_spaces, ignore_empty_lines, record_separator, null_string,
            header_comments, header, skip_header_record, allow_missing_column_names,
            ignore_header_case, trim, trailing_delimiter, auto_flush, mutable_records,
        ).expect("predefined format is always valid")
    }

    /// Creates a new CSV format with the specified delimiter.
    pub fn new_format(delimiter: char) -> Result<Self, CsvError> {
        Self::new(delimiter, None, None, None, None, false, false, None, None, None, None,
                  false, false, false, false, false, false, false)
    }

    // ---- Predefined formats ----

    /// Standard comma separated format (DEFAULT).
    pub fn default_format() -> Self {
        Self::new_unchecked(
            COMMA, Some(DOUBLE_QUOTE_CHAR), None, None, None,
            false, true, Some(CRLF.to_string()), None, None, None,
            false, false, false, false, false, false, false,
        )
    }

    pub fn excel() -> Self {
        Self::default_format()
            .with_ignore_empty_lines(false)
            .expect("valid")
            .with_allow_missing_column_names(true)
            .expect("valid")
    }

    pub fn rfc4180() -> Self {
        Self::default_format()
            .with_ignore_empty_lines(false)
            .expect("valid")
    }

    pub fn tdf() -> Self {
        Self::default_format()
            .with_delimiter(TAB)
            .expect("valid")
            .with_ignore_surrounding_spaces(true)
            .expect("valid")
    }

    pub fn mysql() -> Self {
        Self::default_format()
            .with_delimiter(TAB).expect("valid")
            .with_escape_char(Some(BACKSLASH)).expect("valid")
            .with_ignore_empty_lines(false).expect("valid")
            .with_quote_char(None).expect("valid")
            .with_record_separator_str(Some("\n".to_string())).expect("valid")
            .with_null_string(Some("\\N".to_string())).expect("valid")
            .with_quote_mode(Some(QuoteMode::ALL_NON_NULL)).expect("valid")
    }

    pub fn informix_unload() -> Self {
        Self::default_format()
            .with_delimiter(PIPE).expect("valid")
            .with_escape_char(Some(BACKSLASH)).expect("valid")
            .with_quote_char(Some(DOUBLE_QUOTE_CHAR)).expect("valid")
            .with_record_separator_str(Some("\n".to_string())).expect("valid")
    }

    pub fn informix_unload_csv() -> Self {
        Self::default_format()
            .with_delimiter(COMMA).expect("valid")
            .with_quote_char(Some(DOUBLE_QUOTE_CHAR)).expect("valid")
            .with_record_separator_str(Some("\n".to_string())).expect("valid")
    }

    pub fn postgresql_csv() -> Self {
        Self::default_format()
            .with_delimiter(COMMA).expect("valid")
            .with_escape_char(Some(DOUBLE_QUOTE_CHAR)).expect("valid")
            .with_ignore_empty_lines(false).expect("valid")
            .with_quote_char(Some(DOUBLE_QUOTE_CHAR)).expect("valid")
            .with_record_separator_str(Some("\n".to_string())).expect("valid")
            .with_null_string(Some(EMPTY.to_string())).expect("valid")
            .with_quote_mode(Some(QuoteMode::ALL_NON_NULL)).expect("valid")
    }

    pub fn postgresql_text() -> Self {
        Self::default_format()
            .with_delimiter(TAB).expect("valid")
            .with_escape_char(Some(DOUBLE_QUOTE_CHAR)).expect("valid")
            .with_ignore_empty_lines(false).expect("valid")
            .with_quote_char(Some(DOUBLE_QUOTE_CHAR)).expect("valid")
            .with_record_separator_str(Some("\n".to_string())).expect("valid")
            .with_null_string(Some("\\N".to_string())).expect("valid")
            .with_quote_mode(Some(QuoteMode::ALL_NON_NULL)).expect("valid")
    }

    // ---- Validation ----

    pub fn validate(&self) -> Result<(), CsvError> {
        if is_line_break(self.delimiter) {
            return Err(CsvError::IllegalArgument("The delimiter cannot be a line break".to_string()));
        }
        if let Some(q) = self.quote_character {
            if q == self.delimiter {
                return Err(CsvError::IllegalArgument(format!(
                    "The quoteChar character and the delimiter cannot be the same ('{}')", q
                )));
            }
        }
        if let Some(e) = self.escape_character {
            if e == self.delimiter {
                return Err(CsvError::IllegalArgument(format!(
                    "The escape character and the delimiter cannot be the same ('{}')", e
                )));
            }
        }
        if let Some(c) = self.comment_marker {
            if c == self.delimiter {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the delimiter cannot be the same ('{}')", c
                )));
            }
        }
        if let (Some(q), Some(c)) = (self.quote_character, self.comment_marker) {
            if q == c {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start character and the quoteChar cannot be the same ('{}')", c
                )));
            }
        }
        if let (Some(e), Some(c)) = (self.escape_character, self.comment_marker) {
            if e == c {
                return Err(CsvError::IllegalArgument(format!(
                    "The comment start and the escape character cannot be the same ('{}')", c
                )));
            }
        }
        if self.escape_character.is_none() && self.quote_mode == Some(QuoteMode::NONE) {
            return Err(CsvError::IllegalArgument(
                "No quotes mode set but no escape character is set".to_string()
            ));
        }
        // check header duplicates
        if let Some(ref header) = self.header {
            let mut seen = HashSet::new();
            for h in header {
                if !seen.insert(h.as_str()) {
                    return Err(CsvError::IllegalArgument(format!(
                        "The header contains a duplicate entry: '{}' in {:?}", h, header
                    )));
                }
            }
        }
        Ok(())
    }

    // ---- Accessors ----

    pub fn get_delimiter(&self) -> char { self.delimiter }
    pub fn get_quote_character(&self) -> Option<char> { self.quote_character }
    pub fn get_quote_mode(&self) -> Option<QuoteMode> { self.quote_mode }
    pub fn get_comment_marker(&self) -> Option<char> { self.comment_marker }
    pub fn get_escape_character(&self) -> Option<char> { self.escape_character }
    pub fn get_ignore_surrounding_spaces(&self) -> bool { self.ignore_surrounding_spaces }
    pub fn get_allow_missing_column_names(&self) -> bool { self.allow_missing_column_names }
    pub fn get_ignore_empty_lines(&self) -> bool { self.ignore_empty_lines }
    pub fn get_record_separator(&self) -> Option<&str> { self.record_separator.as_deref() }
    pub fn get_null_string(&self) -> Option<&str> { self.null_string.as_deref() }
    pub fn get_header_comments(&self) -> Option<Vec<String>> { self.header_comments.clone() }
    pub fn get_header(&self) -> Option<Vec<String>> { self.header.clone() }
    pub fn get_skip_header_record(&self) -> bool { self.skip_header_record }
    pub fn get_ignore_header_case(&self) -> bool { self.ignore_header_case }
    pub fn get_trailing_delimiter(&self) -> bool { self.trailing_delimiter }
    pub fn get_trim(&self) -> bool { self.trim }
    pub fn get_auto_flush(&self) -> bool { self.auto_flush }
    pub fn is_mutable_records(&self) -> bool { self.mutable_records }

    pub fn is_comment_marker_set(&self) -> bool { self.comment_marker.is_some() }
    pub fn is_escape_character_set(&self) -> bool { self.escape_character.is_some() }
    pub fn is_null_string_set(&self) -> bool { self.null_string.is_some() }
    pub fn is_quote_character_set(&self) -> bool { self.quote_character.is_some() }

    // ---- with_* builders (consuming) ----

    pub fn with_delimiter(mut self, delimiter: char) -> Result<Self, CsvError> {
        if is_line_break(delimiter) {
            return Err(CsvError::IllegalArgument("The delimiter cannot be a line break".to_string()));
        }
        self.delimiter = delimiter;
        self.validate()?;
        Ok(self)
    }

    pub fn with_quote_char(mut self, quote: Option<char>) -> Result<Self, CsvError> {
        if let Some(q) = quote {
            if is_line_break(q) {
                return Err(CsvError::IllegalArgument("The quoteChar cannot be a line break".to_string()));
            }
        }
        self.quote_character = quote;
        self.validate()?;
        Ok(self)
    }

    pub fn with_quote_mode(mut self, mode: Option<QuoteMode>) -> Result<Self, CsvError> {
        self.quote_mode = mode;
        self.validate()?;
        Ok(self)
    }

    pub fn with_comment_marker(mut self, marker: Option<char>) -> Result<Self, CsvError> {
        if let Some(c) = marker {
            if is_line_break(c) {
                return Err(CsvError::IllegalArgument("The comment start marker character cannot be a line break".to_string()));
            }
        }
        self.comment_marker = marker;
        self.validate()?;
        Ok(self)
    }

    pub fn with_escape_char(mut self, escape: Option<char>) -> Result<Self, CsvError> {
        if let Some(e) = escape {
            if is_line_break(e) {
                return Err(CsvError::IllegalArgument("The escape character cannot be a line break".to_string()));
            }
        }
        self.escape_character = escape;
        self.validate()?;
        Ok(self)
    }

    pub fn with_ignore_surrounding_spaces(mut self, v: bool) -> Result<Self, CsvError> {
        self.ignore_surrounding_spaces = v;
        Ok(self)
    }

    pub fn with_allow_missing_column_names(mut self, v: bool) -> Result<Self, CsvError> {
        self.allow_missing_column_names = v;
        Ok(self)
    }

    pub fn with_ignore_empty_lines(mut self, v: bool) -> Result<Self, CsvError> {
        self.ignore_empty_lines = v;
        Ok(self)
    }

    pub fn with_record_separator_str(mut self, sep: Option<String>) -> Result<Self, CsvError> {
        self.record_separator = sep;
        Ok(self)
    }

    pub fn with_record_separator_char(self, c: char) -> Result<Self, CsvError> {
        self.with_record_separator_str(Some(c.to_string()))
    }

    pub fn with_null_string(mut self, s: Option<String>) -> Result<Self, CsvError> {
        self.null_string = s;
        Ok(self)
    }

    pub fn with_header_comments(mut self, comments: Option<Vec<String>>) -> Result<Self, CsvError> {
        self.header_comments = comments;
        Ok(self)
    }

    pub fn with_header(mut self, header: Option<Vec<String>>) -> Result<Self, CsvError> {
        self.header = header;
        self.validate()?;
        Ok(self)
    }

    pub fn with_skip_header_record(mut self, v: bool) -> Result<Self, CsvError> {
        self.skip_header_record = v;
        Ok(self)
    }

    pub fn with_ignore_header_case(mut self, v: bool) -> Result<Self, CsvError> {
        self.ignore_header_case = v;
        Ok(self)
    }

    pub fn with_trailing_delimiter(mut self, v: bool) -> Result<Self, CsvError> {
        self.trailing_delimiter = v;
        Ok(self)
    }

    pub fn with_trim(mut self, v: bool) -> Result<Self, CsvError> {
        self.trim = v;
        Ok(self)
    }

    pub fn with_auto_flush(mut self, v: bool) -> Result<Self, CsvError> {
        self.auto_flush = v;
        Ok(self)
    }

    pub fn with_mutable_records(mut self, v: bool) -> Result<Self, CsvError> {
        self.mutable_records = v;
        Ok(self)
    }

    pub fn with_first_record_as_header(self) -> Result<Self, CsvError> {
        self.with_header(Some(vec![]))?
            .with_skip_header_record(true)
    }

    pub fn with_system_record_separator(self) -> Result<Self, CsvError> {
        self.with_record_separator_str(Some("\n".to_string()))
    }

    // ---- format() - formats values as a single CSV record string ----

    /// Formats the specified values as a CSV record.
    pub fn format(&self, values: &[Option<&str>]) -> String {
        let mut out = String::new();
        self.print_record_to_string(&mut out, values);
        // trim the trailing record separator
        out.trim_end_matches(|c: char| c == '\r' || c == '\n').to_string()
    }

    fn print_record_to_string(&self, out: &mut String, values: &[Option<&str>]) {
        for (i, val) in values.iter().enumerate() {
            self.print_value_to_string(out, *val, i == 0);
        }
        self.println_to_string(out);
    }

    fn println_to_string(&self, out: &mut String) {
        if self.trailing_delimiter {
            out.push(self.delimiter);
        }
        if let Some(ref sep) = self.record_separator {
            out.push_str(sep);
        }
    }

    fn trim_str<'a>(&self, s: &'a str) -> &'a str {
        s.trim_matches(|c: char| c <= SP)
    }

    fn print_value_to_string(&self, out: &mut String, value: Option<&str>, new_record: bool) {
        if !new_record {
            out.push(self.delimiter);
        }

        let char_sequence: String;
        let cs: &str;

        if value.is_none() {
            // null value
            if self.null_string.is_none() {
                cs = EMPTY;
                // null object -> out.append(value) which appends empty
                out.push_str(cs);
                return;
            } else {
                let ns = self.null_string.as_deref().unwrap_or("");
                if self.quote_mode == Some(QuoteMode::ALL) {
                    if let Some(q) = self.quote_character {
                        char_sequence = format!("{}{}{}", q, ns, q);
                        cs = &char_sequence;
                    } else {
                        cs = ns;
                    }
                } else {
                    cs = ns;
                }
                // For null values we just append (no quote/escape)
                out.push_str(cs);
                return;
            }
        }

        let raw = value.unwrap();
        let trimmed;
        let to_print: &str = if self.trim {
            trimmed = self.trim_str(raw).to_string();
            &trimmed
        } else {
            raw
        };

        if self.is_quote_character_set() {
            self.print_and_quote(out, to_print, to_print, new_record, false);
        } else if self.is_escape_character_set() {
            self.print_and_escape(out, to_print);
        } else {
            out.push_str(to_print);
        }
    }

    fn print_and_escape(&self, out: &mut String, value: &str) {
        let delim = self.delimiter;
        let escape = self.escape_character.unwrap();
        let chars: Vec<char> = value.chars().collect();
        let mut start = 0usize;

        for (pos, &c) in chars.iter().enumerate() {
            if c == CR || c == LF || c == delim || c == escape {
                // write segment up to here
                for i in start..pos {
                    out.push(chars[i]);
                }
                let escaped = if c == LF { 'n' } else if c == CR { 'r' } else { c };
                out.push(escape);
                out.push(escaped);
                start = pos + 1;
            }
        }
        for i in start..chars.len() {
            out.push(chars[i]);
        }
    }

    /// print_and_quote: `is_value` indicates whether the caller is a non-null value
    fn print_and_quote(&self, out: &mut String, _object_str: &str, value: &str, new_record: bool, is_numeric: bool) {
        let delim = self.delimiter;
        let quote_char = self.quote_character.unwrap();
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len();

        let quote_mode_policy = self.quote_mode.unwrap_or(QuoteMode::MINIMAL);

        let mut do_quote = false;
        match quote_mode_policy {
            QuoteMode::ALL | QuoteMode::ALL_NON_NULL => {
                do_quote = true;
            }
            QuoteMode::NON_NUMERIC => {
                do_quote = !is_numeric;
            }
            QuoteMode::NONE => {
                self.print_and_escape(out, value);
                return;
            }
            QuoteMode::MINIMAL => {
                if len == 0 {
                    if new_record {
                        do_quote = true;
                    }
                } else {
                    let first = chars[0];
                    if (first as u32) <= (COMMENT as u32) {
                        do_quote = true;
                    } else {
                        let mut found = false;
                        for &c in &chars {
                            if c == LF || c == CR || c == quote_char || c == delim {
                                found = true;
                                break;
                            }
                        }
                        if found {
                            do_quote = true;
                        } else if !chars.is_empty() {
                            let last = *chars.last().unwrap();
                            if (last as u32) <= (SP as u32) {
                                do_quote = true;
                            }
                        }
                    }
                }
            }
        }

        if !do_quote {
            out.push_str(value);
            return;
        }

        // encapsulate
        out.push(quote_char);
        let mut start = 0usize;
        for pos in 0..len {
            let c = chars[pos];
            if c == quote_char {
                // write up to and including this char
                for i in start..=pos {
                    out.push(chars[i]);
                }
                start = pos; // will write quote_char again on next segment
            }
        }
        // write remaining
        for i in start..len {
            out.push(chars[i]);
        }
        out.push(quote_char);
    }

    // ---- println / printRecord (used by printer) ----

    pub fn println(&self, out: &mut String) {
        if self.trailing_delimiter {
            out.push(self.delimiter);
        }
        if let Some(ref sep) = self.record_separator {
            out.push_str(sep);
        }
    }

    pub fn print_record(&self, out: &mut String, values: &[Option<&str>]) {
        for (i, val) in values.iter().enumerate() {
            self.print_value_to_string(out, *val, i == 0);
        }
        self.println(out);
    }
}

// ---- PartialEq matching Java equals() fields ----

impl PartialEq for CSVFormat {
    fn eq(&self, other: &Self) -> bool {
        self.delimiter == other.delimiter
            && self.quote_mode == other.quote_mode
            && self.quote_character == other.quote_character
            && self.comment_marker == other.comment_marker
            && self.escape_character == other.escape_character
            && self.null_string == other.null_string
            && self.header == other.header
            && self.ignore_surrounding_spaces == other.ignore_surrounding_spaces
            && self.ignore_empty_lines == other.ignore_empty_lines
            && self.skip_header_record == other.skip_header_record
            && self.record_separator == other.record_separator
    }
}

impl Eq for CSVFormat {}

impl std::hash::Hash for CSVFormat {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let prime: i32 = 31;
        let mut result: i32 = 1;
        result = prime.wrapping_mul(result).wrapping_add(self.delimiter as i32);
        result = prime.wrapping_mul(result).wrapping_add(match self.quote_mode {
            None => 0,
            Some(qm) => qm as i32 + 1,
        });
        result = prime.wrapping_mul(result).wrapping_add(match self.quote_character {
            None => 0,
            Some(q) => q as i32,
        });
        result = prime.wrapping_mul(result).wrapping_add(match self.comment_marker {
            None => 0,
            Some(c) => c as i32,
        });
        result = prime.wrapping_mul(result).wrapping_add(match self.escape_character {
            None => 0,
            Some(e) => e as i32,
        });
        if let Some(ref ns) = self.null_string {
            let mut h: i32 = 0;
            for b in ns.bytes() {
                h = h.wrapping_mul(31).wrapping_add(b as i32);
            }
            result = prime.wrapping_mul(result).wrapping_add(h);
        }
        result = prime.wrapping_mul(result).wrapping_add(if self.ignore_surrounding_spaces { 1231 } else { 1237 });
        result = prime.wrapping_mul(result).wrapping_add(if self.ignore_header_case { 1231 } else { 1237 });
        result = prime.wrapping_mul(result).wrapping_add(if self.ignore_empty_lines { 1231 } else { 1237 });
        result = prime.wrapping_mul(result).wrapping_add(if self.skip_header_record { 1231 } else { 1237 });
        if let Some(ref rs) = self.record_separator {
            let mut h: i32 = 0;
            for b in rs.bytes() {
                h = h.wrapping_mul(31).wrapping_add(b as i32);
            }
            result = prime.wrapping_mul(result).wrapping_add(h);
        }
        // Arrays.hashCode(header)
        let header_hash: i32 = match &self.header {
            None => 0,
            Some(hdr) => {
                let mut h: i32 = 1;
                for s in hdr {
                    let mut sh: i32 = 0;
                    for b in s.bytes() {
                        sh = sh.wrapping_mul(31).wrapping_add(b as i32);
                    }
                    h = h.wrapping_mul(31).wrapping_add(sh);
                }
                h
            }
        };
        result = prime.wrapping_mul(result).wrapping_add(header_hash);
        result.hash(state);
    }
}

impl fmt::Display for CSVFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Delimiter=<{}>", self.delimiter)?;
        if self.is_escape_character_set() {
            write!(f, " Escape=<{}>", self.escape_character.unwrap())?;
        }
        if self.is_quote_character_set() {
            write!(f, " QuoteChar=<{}>", self.quote_character.unwrap())?;
        }
        if self.is_comment_marker_set() {
            write!(f, " CommentStart=<{}>", self.comment_marker.unwrap())?;
        }
        if self.is_null_string_set() {
            write!(f, " NullString=<{}>", self.null_string.as_deref().unwrap())?;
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
        if let Some(ref h) = self.header {
            write!(f, " Header:{:?}", h)?;
        }
        Ok(())
    }
}

/// Predefined enum with get_format()
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Predefined {
    Default,
    Excel,
    InformixUnload,
    InformixUnloadCsv,
    MySQL,
    PostgreSQLCsv,
    PostgreSQLText,
    RFC4180,
    TDF,
}

impl Predefined {
    pub fn get_format(&self) -> CSVFormat {
        match self {
            Predefined::Default => CSVFormat::default_format(),
            Predefined::Excel => CSVFormat::excel(),
            Predefined::InformixUnload => CSVFormat::informix_unload(),
            Predefined::InformixUnloadCsv => CSVFormat::informix_unload_csv(),
            Predefined::MySQL => CSVFormat::mysql(),
            Predefined::PostgreSQLCsv => CSVFormat::postgresql_csv(),
            Predefined::PostgreSQLText => CSVFormat::postgresql_text(),
            Predefined::RFC4180 => CSVFormat::rfc4180(),
            Predefined::TDF => CSVFormat::tdf(),
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "Default" => Some(Predefined::Default),
            "Excel" => Some(Predefined::Excel),
            "InformixUnload" => Some(Predefined::InformixUnload),
            "InformixUnloadCsv" => Some(Predefined::InformixUnloadCsv),
            "MySQL" => Some(Predefined::MySQL),
            "PostgreSQLCsv" => Some(Predefined::PostgreSQLCsv),
            "PostgreSQLText" => Some(Predefined::PostgreSQLText),
            "RFC4180" => Some(Predefined::RFC4180),
            "TDF" => Some(Predefined::TDF),
            _ => None,
        }
    }
}

/// Lazy statics for predefined formats
pub mod predefined {
    use super::*;

    pub fn DEFAULT() -> CSVFormat { CSVFormat::default_format() }
    pub fn EXCEL() -> CSVFormat { CSVFormat::excel() }
    pub fn RFC4180() -> CSVFormat { CSVFormat::rfc4180() }
    pub fn TDF() -> CSVFormat { CSVFormat::tdf() }
    pub fn MYSQL() -> CSVFormat { CSVFormat::mysql() }
    pub fn INFORMIX_UNLOAD() -> CSVFormat { CSVFormat::informix_unload() }
    pub fn INFORMIX_UNLOAD_CSV() -> CSVFormat { CSVFormat::informix_unload_csv() }
    pub fn POSTGRESQL_CSV() -> CSVFormat { CSVFormat::postgresql_csv() }
    pub fn POSTGRESQL_TEXT() -> CSVFormat { CSVFormat::postgresql_text() }
}
