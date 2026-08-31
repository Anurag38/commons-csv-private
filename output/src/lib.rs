pub mod constants;
pub mod enums;
pub mod error;
pub mod token;
pub mod format;
pub mod format_print;
pub mod reader;
pub mod lexer;
pub mod parser;
pub mod record;
pub mod printer;

pub use enums::{QuoteMode, DuplicateHeaderMode};
pub use error::CsvError;
pub use format::{CsvFormat, CsvFormatBuilder};
pub use parser::CsvParser;
pub use printer::CsvPrinter;
pub use record::CsvRecord;

#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::format::CsvFormat;
    use crate::parser::CsvParser;

    #[test]
    fn test_simple_parse() {
        let csv = "a,b,c\n1,2,3\n";
        let format = CsvFormat::default_format();
        let parser = CsvParser::new(format, csv.as_bytes()).unwrap();
        let records: Vec<_> = parser.map(|r| r.unwrap()).collect();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].get(0), Some("a"));
        assert_eq!(records[0].get(1), Some("b"));
        assert_eq!(records[0].get(2), Some("c"));
        assert_eq!(records[1].get(0), Some("1"));
        assert_eq!(records[1].get(2), Some("3"));
    }

    #[test]
    fn test_quoted_fields() {
        let csv = "\"hello world\",\"foo,bar\"\n";
        let format = CsvFormat::rfc4180();
        let parser = CsvParser::new(format, csv.as_bytes()).unwrap();
        let records: Vec<_> = parser.map(|r| r.unwrap()).collect();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].get(0), Some("hello world"));
        assert_eq!(records[0].get(1), Some("foo,bar"));
    }

    #[test]
    fn test_header() {
        let csv = "name,age\nAlice,30\nBob,25\n";
        let format = CsvFormat::default_format().builder()
            .set_header(vec!["name".to_string(), "age".to_string()])
            .build().unwrap();
        let parser = CsvParser::new(format, csv.as_bytes()).unwrap();
        let records: Vec<_> = parser.map(|r| r.unwrap()).collect();
        // With explicit headers, first row is NOT skipped by default
        assert_eq!(records[0].get_by_name("name"), Some("name"));
    }

    #[test]
    fn test_auto_header() {
        let csv = "name,age\nAlice,30\nBob,25\n";
        let format = CsvFormat::default_format().builder()
            .set_header(vec![]) // empty = read from first row
            .build().unwrap();
        let parser = CsvParser::new(format, csv.as_bytes()).unwrap();
        let records: Vec<_> = parser.map(|r| r.unwrap()).collect();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].get_by_name("name"), Some("Alice"));
        assert_eq!(records[0].get_by_name("age"), Some("30"));
        assert_eq!(records[1].get_by_name("name"), Some("Bob"));
    }

    #[test]
    fn test_empty_lines_ignored() {
        let csv = "\n\na,b\n\nc,d\n";
        let format = CsvFormat::default_format();
        let parser = CsvParser::new(format, csv.as_bytes()).unwrap();
        let records: Vec<_> = parser.map(|r| r.unwrap()).collect();
        // ignoreEmptyLines is true by default
        assert_eq!(records.len(), 2);
    }

    #[test]
    fn test_comment_lines() {
        let csv = "# This is a comment\na,b\nc,d\n";
        let format = CsvFormat::default_format().builder()
            .set_comment_marker('#')
            .build().unwrap();
        let parser = CsvParser::new(format, csv.as_bytes()).unwrap();
        let records: Vec<_> = parser.map(|r| r.unwrap()).collect();
        assert_eq!(records.len(), 2);
        assert!(records[0].comment().is_some());
        assert_eq!(records[0].comment(), Some("This is a comment"));
    }
}
