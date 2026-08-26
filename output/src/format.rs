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
    pub fn default_format() -> CsvFormat {
        CsvFormatBuilder::new().build().unwrap()
    }

    pub fn excel() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter(COMMA.to_string())
            .quote(Some(DOUBLE_QUOTE))
            .build()
            .unwrap()
    }

    pub fn rfc4180() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter(COMMA.to_string())
            .quote(Some(DOUBLE_QUOTE))
            .record_separator(Some("\r\n".to_string()))
            .build()
            .unwrap()
    }

    pub fn tdf() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter('\t'.to_string())
            .quote(Some(DOUBLE_QUOTE))
            .build()
            .unwrap()
    }

    pub fn mysql() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter('\t'.to_string())
            .escape(Some('\\'))
            .ignore_empty_lines(false)
            .quote(None)
            .null_string(Some("\\N".to_string()))
            .record_separator(Some("\n".to_string()))
            .build()
            .unwrap()
    }

    pub fn oracle() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter(','.to_string())
            .quote(Some(DOUBLE_QUOTE))
            .build()
            .unwrap()
    }

    pub fn postgresql_csv() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter(COMMA.to_string())
            .quote(Some(DOUBLE_QUOTE))
            .build()
            .unwrap()
    }

    pub fn postgresql_text() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter('\t'.to_string())
            .escape(Some('\\'))
            .quote(None)
            .null_string(Some("\\N".to_string()))
            .build()
            .unwrap()
    }

    pub fn informix_unload() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter('|'.to_string())
            .escape(Some('\\'))
            .build()
            .unwrap()
    }

    pub fn informix_unload_csv() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter(','.to_string())
            .quote(Some(DOUBLE_QUOTE))
            .build()
            .unwrap()
    }

    pub fn mongodb_csv() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter(COMMA.to_string())
            .quote(Some(DOUBLE_QUOTE))
            .build()
            .unwrap()
    }

    pub fn mongodb_tsv() -> CsvFormat {
        CsvFormatBuilder::new()
            .delimiter('\t'.to_string())
            .quote(Some(DOUBLE_QUOTE))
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
        todo!()
    }

    pub fn is_escape_character_set(&self) -> bool {
        todo!()
    }

    pub fn is_comment_marker_set(&self) -> bool {
        todo!()
    }

    pub fn is_null_string_set(&self) -> bool {
        todo!()
    }

    pub fn print_record(&self, values: &[Option<&str>], out: &mut String) -> Result<(), CsvError> {
        todo!()
    }

    pub fn format_value(&self, value: Option<&str>, is_number: bool, out: &mut String, new_record: bool) -> Result<(), CsvError> {
        todo!()
    }

    pub fn println(&self, out: &mut String) {
        todo!()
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
    pub fn new() -> Self {
        CsvFormatBuilder {
            delimiter: ",".to_string(),
            quote_char: Some('"'),
            quote_mode: Some(QuoteMode::Minimal),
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
            duplicate_header_mode: DuplicateHeaderMode::AllowEmpty,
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
}

#[test]
fn test_excel_format_direct() {
    let fmt = CsvFormat::excel();
    assert_eq!(fmt.ignore_empty_lines(), false, "ignore_empty_lines should be false");
    assert_eq!(fmt.allow_missing_column_names(), true, "allow_missing should be true");
    assert_eq!(fmt.quote_mode(), None, "quote_mode should be None");
}

#[test]
fn test_builder_setter_chain() {
    let b = CsvFormatBuilder::new();
    println!("BEFORE: ignore_empty_lines={}", b.ignore_empty_lines);
    let b2 = b.ignore_empty_lines(false);
    println!("AFTER: ignore_empty_lines={}", b2.ignore_empty_lines);
    let fmt = b2.build().unwrap();
    println!("FMT: ignore_empty_lines={}", fmt.ignore_empty_lines());
    assert_eq!(fmt.ignore_empty_lines(), false);
}

#[test]
fn test_excel_direct_fields() {
    let b = CsvFormatBuilder::new()
        .ignore_empty_lines(false)
        .allow_missing_column_names(true)
        .trailing_data(true)
        .lenient_eof(true);
    println!("ignore_empty_lines={}, allow_missing={}, dup={:?}, qm={:?}",
             b.ignore_empty_lines, b.allow_missing_column_names, b.duplicate_header_mode, b.quote_mode);
    let fmt = b.build().unwrap();
    println!("FMT ignore_empty_lines={}, allow_missing={}", fmt.ignore_empty_lines(), fmt.allow_missing_column_names());
}
