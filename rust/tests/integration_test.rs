// Integration tests for CSVFormat parse/print round-trips and predefined format parity.
//
// This file assembles the crate modules via #[path] includes because lib.rs is
// regenerated at land time by the build harness and is intentionally empty here.
// Each sub-module re-exports with pub(crate) visibility so they interoperate.

// ── Module assembly ───────────────────────────────────────────────────────────

#[path = "../src/constants.rs"]
mod constants;

#[path = "../src/csv_exception.rs"]
mod csv_exception;

#[path = "../src/quote_mode.rs"]
mod quote_mode;

#[path = "../src/duplicate_header_mode.rs"]
mod duplicate_header_mode;

#[path = "../src/token.rs"]
mod token;

#[path = "../src/csv_record.rs"]
mod csv_record;

#[path = "../src/extended_buffered_reader.rs"]
mod extended_buffered_reader;

#[path = "../src/lexer.rs"]
mod lexer;

#[path = "../src/csv_format.rs"]
mod csv_format;

#[path = "../src/csv_printer.rs"]
mod csv_printer;

#[path = "../src/csv_parser.rs"]
mod csv_parser;

// The source modules use `crate::CsvError`; expose it at the test-binary root.
use csv_exception::CsvError;

// ── Re-exports for ergonomic test code ────────────────────────────────────────

use csv_format::{Builder, CsvFormat};
use csv_printer::CsvPrinter;
use quote_mode::QuoteMode;
use std::io::Cursor;

// ── Predefined format tests (golden runner: predefined-parity) ────────────────

#[test]
fn test_predefined_formats_basic_settings() {
    // Default: comma, CRLF, double-quote
    let def = CsvFormat::default_format();
    assert_eq!(def.get_delimiter_string(), ",");
    assert_eq!(def.get_record_separator(), Some("\r\n"));
    assert_eq!(def.get_quote_character(), Some('"'));
    assert!(def.get_ignore_empty_lines());

    // RFC4180: same but no ignore-empty-lines
    let rfc = CsvFormat::rfc4180();
    assert!(!rfc.get_ignore_empty_lines());
    assert_eq!(rfc.get_delimiter_string(), ",");

    // TDF: tab-delimited, ignore surrounding spaces
    let tdf = CsvFormat::tdf();
    assert_eq!(tdf.get_delimiter_string(), "\t");
    assert!(tdf.get_ignore_surrounding_spaces());

    // Excel: comma, no ignore-empty, allow missing col names
    let excel = CsvFormat::excel();
    assert_eq!(excel.get_delimiter_string(), ",");
    assert!(!excel.get_ignore_empty_lines());
    assert!(excel.get_allow_missing_column_names());
}

#[test]
fn test_predefined_formats_mysql_settings() {
    let mysql = CsvFormat::mysql();
    assert_eq!(mysql.get_delimiter_string(), "\t");
    assert_eq!(mysql.get_escape_character(), Some('\\'));
    assert!(mysql.get_quote_character().is_none());
    assert_eq!(mysql.get_record_separator(), Some("\n"));
    assert_eq!(mysql.get_null_string(), Some("\\N"));
    assert_eq!(mysql.get_quote_mode(), Some(QuoteMode::AllNonNull));
}

#[test]
fn test_predefined_formats_postgresql_csv() {
    let pg = CsvFormat::postgresql_csv();
    assert_eq!(pg.get_delimiter_string(), ",");
    assert!(pg.get_escape_character().is_none());
    assert!(!pg.get_ignore_empty_lines());
    assert_eq!(pg.get_null_string(), Some(""));
    assert_eq!(pg.get_quote_mode(), Some(QuoteMode::AllNonNull));
    assert_eq!(pg.get_record_separator(), Some("\n"));
}

#[test]
fn test_predefined_formats_output() {
    // Default: simple CSV with CRLF
    let fmt = CsvFormat::default_format();
    let mut buf = Vec::<u8>::new();
    fmt.print_record(&mut buf, &["hello", "world"]).unwrap();
    assert_eq!(String::from_utf8(buf).unwrap(), "hello,world\r\n");

    // TDF
    let tdf = CsvFormat::tdf();
    let mut buf2 = Vec::<u8>::new();
    tdf.print_record(&mut buf2, &["a", "b", "c"]).unwrap();
    assert_eq!(String::from_utf8(buf2).unwrap(), "a\tb\tc\r\n");

    // RFC4180
    let rfc = CsvFormat::rfc4180();
    let mut buf3 = Vec::<u8>::new();
    rfc.print_record(&mut buf3, &["x", "y"]).unwrap();
    assert_eq!(String::from_utf8(buf3).unwrap(), "x,y\r\n");
}

#[test]
fn test_predefined_formats_mysql_escape_lf_cr() {
    // MySQL escape mode: LF → \n (two chars), CR → \r (two chars)
    let mysql = CsvFormat::mysql();
    let s = mysql.format_values(&["line1\nline2"]).unwrap();
    assert_eq!(s, "line1\\nline2");

    let s2 = mysql.format_values(&["col1\r\ncol2"]).unwrap();
    assert_eq!(s2, "col1\\r\\ncol2");
}

#[test]
fn test_predefined_formats_all_buildable() {
    use csv_format::Predefined;
    let all = [
        Predefined::Default,
        Predefined::Excel,
        Predefined::InformixUnload,
        Predefined::InformixUnloadCsv,
        Predefined::MongoDbCsv,
        Predefined::MongoDbTsv,
        Predefined::MySql,
        Predefined::Oracle,
        Predefined::PostgresqlCsv,
        Predefined::PostgresqlText,
        Predefined::Rfc4180,
        Predefined::Tdf,
    ];
    for p in &all {
        let _ = p.get_format();
    }
}

// ── Quoting mode tests (golden runner: quoting-parity) ───────────────────────

#[test]
fn test_quoting_modes_all_quotes_every_field() {
    let fmt = Builder::create()
        .set_quote_mode(Some(QuoteMode::All))
        .get()
        .unwrap();
    let s = fmt.format_values(&["a", "b", "123"]).unwrap();
    assert_eq!(s, "\"a\",\"b\",\"123\"");
}

#[test]
fn test_quoting_modes_minimal_no_special_chars() {
    let fmt = Builder::create()
        .set_quote_mode(Some(QuoteMode::Minimal))
        .get()
        .unwrap();
    // No special chars → no quotes
    assert_eq!(fmt.format_values(&["plain", "text"]).unwrap(), "plain,text");
    // Delimiter in value → quoted
    assert_eq!(fmt.format_values(&["a,b"]).unwrap(), "\"a,b\"");
}

#[test]
fn test_quoting_modes_minimal_empty_first_field_quoted() {
    // MINIMAL: empty first field is quoted; empty non-first field is not
    let fmt = CsvFormat::default_format();
    assert_eq!(fmt.format_values(&[""]).unwrap(), "\"\"");
    assert_eq!(fmt.format_values(&["a", ""]).unwrap(), "a,");
}

#[test]
fn test_quoting_modes_all_non_null() {
    let fmt = Builder::create()
        .set_quote_mode(Some(QuoteMode::AllNonNull))
        .get()
        .unwrap();
    let s = fmt.format_values(&["a", "b"]).unwrap();
    assert_eq!(s, "\"a\",\"b\"");
}

#[test]
fn test_quoting_modes_non_numeric_quotes_strings() {
    // In Rust impl all &str values are treated as non-numeric → all quoted
    let fmt = Builder::create()
        .set_quote_mode(Some(QuoteMode::NonNumeric))
        .get()
        .unwrap();
    let s = fmt.format_values(&["hello", "world"]).unwrap();
    assert_eq!(s, "\"hello\",\"world\"");
}

#[test]
fn test_quoting_modes_none_uses_escape() {
    let fmt = Builder::new_format_with_escape(',', '\\').unwrap();
    let s = fmt.format_values(&["a,b", "c"]).unwrap();
    assert_eq!(s, "a\\,b,c");
}

#[test]
fn test_quoting_escape_lf_becomes_backslash_n() {
    // Escape mode: LF → \n (two chars), CR → \r (two chars)
    let fmt = Builder::create()
        .set_escape_char('\\')
        .set_quote(None)
        .get()
        .unwrap();
    let mut buf = Vec::<u8>::new();
    fmt.print_value("a\nb", &mut buf, true).unwrap();
    assert_eq!(String::from_utf8(buf).unwrap(), "a\\nb");

    let mut buf2 = Vec::<u8>::new();
    fmt.print_value("a\rb", &mut buf2, true).unwrap();
    assert_eq!(String::from_utf8(buf2).unwrap(), "a\\rb");
}

// ── Header handling tests (golden runner: header-parity) ─────────────────────

#[test]
fn test_header_handling_defined_header_emitted_by_printer() {
    let fmt = Builder::create()
        .set_header(Some(vec!["name".to_string(), "age".to_string()]))
        .get()
        .unwrap();
    let mut buf = Vec::<u8>::new();
    {
        let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        printer.print_record(["Alice", "30"]).unwrap();
    }
    let s = String::from_utf8(buf).unwrap();
    assert!(s.starts_with("name,age\r\n"), "header must be first: {}", s);
    assert!(s.contains("Alice,30\r\n"));
}

#[test]
fn test_header_handling_skip_header_record() {
    let fmt = Builder::create()
        .set_header(Some(vec!["id".to_string(), "val".to_string()]))
        .set_skip_header_record(true)
        .get()
        .unwrap();
    let mut buf = Vec::<u8>::new();
    {
        let mut printer = CsvPrinter::new(&mut buf, fmt).unwrap();
        printer.print_record(["1", "foo"]).unwrap();
    }
    // skip_header_record=true → header NOT printed
    assert_eq!(String::from_utf8(buf).unwrap(), "1,foo\r\n");
}

#[test]
fn test_header_handling_parse_reads_header_from_first_line() {
    let fmt = Builder::create()
        .set_header(Some(vec![]))
        .get()
        .unwrap();
    let input = Cursor::new("name,age\r\nAlice,30\r\n".as_bytes().to_vec());
    let mut parser = fmt.parse(input).unwrap();
    let rec = parser.next_record().unwrap().unwrap();
    assert_eq!(rec.get_name("name").unwrap(), "Alice");
    assert_eq!(rec.get_name("age").unwrap(), "30");
}

#[test]
fn test_header_handling_explicit_header_with_skip() {
    let fmt = Builder::create()
        .set_header(Some(vec!["x".to_string(), "y".to_string()]))
        .set_skip_header_record(true)
        .get()
        .unwrap();
    let input = Cursor::new("x,y\r\n1,2\r\n".as_bytes().to_vec());
    let mut parser = fmt.parse(input).unwrap();
    let rec = parser.next_record().unwrap().unwrap();
    assert_eq!(rec.get_name("x").unwrap(), "1");
    assert_eq!(rec.get_name("y").unwrap(), "2");
}

// ── Round-trip tests (golden runner: roundtrip-parity) ───────────────────────

#[test]
fn test_roundtrip_basic_default_format() {
    let fmt = CsvFormat::default_format();
    let input = "a,b,c\r\n1,2,3\r\n";
    let cursor = Cursor::new(input.as_bytes().to_vec());
    let mut parser = fmt.parse(cursor).unwrap();
    let records = parser.get_records().unwrap();

    let mut out = Vec::<u8>::new();
    let mut printer = fmt.print(&mut out).unwrap();
    for rec in &records {
        printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
    }
    drop(printer);
    assert_eq!(String::from_utf8(out).unwrap(), input);
}

#[test]
fn test_roundtrip_with_quotes() {
    let fmt = CsvFormat::default_format();
    let input = "\"hello, world\",foo\r\n\"say \"\"hi\"\"\",bar\r\n";
    let cursor = Cursor::new(input.as_bytes().to_vec());
    let mut parser = fmt.parse(cursor).unwrap();
    let records = parser.get_records().unwrap();

    assert_eq!(records[0].values(), &["hello, world", "foo"]);
    assert_eq!(records[1].values(), &["say \"hi\"", "bar"]);

    let mut out = Vec::<u8>::new();
    let mut printer = fmt.print(&mut out).unwrap();
    for rec in &records {
        printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
    }
    drop(printer);
    assert_eq!(String::from_utf8(out).unwrap(), input);
}

#[test]
fn test_roundtrip_with_newlines_in_fields() {
    let fmt = CsvFormat::default_format();
    let input = "\"line1\nline2\",end\r\n";
    let cursor = Cursor::new(input.as_bytes().to_vec());
    let mut parser = fmt.parse(cursor).unwrap();
    let records = parser.get_records().unwrap();

    assert_eq!(records[0].get(0).unwrap(), "line1\nline2");
    assert_eq!(records[0].get(1).unwrap(), "end");

    let mut out = Vec::<u8>::new();
    let mut printer = fmt.print(&mut out).unwrap();
    for rec in &records {
        printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
    }
    drop(printer);
    assert_eq!(String::from_utf8(out).unwrap(), input);
}

#[test]
fn test_roundtrip_rfc4180() {
    let fmt = CsvFormat::rfc4180();
    let input = "a,b\r\n\"c,d\",e\r\n";
    let cursor = Cursor::new(input.as_bytes().to_vec());
    let mut parser = fmt.parse(cursor).unwrap();
    let records = parser.get_records().unwrap();
    assert_eq!(records[0].values(), &["a", "b"]);
    assert_eq!(records[1].values(), &["c,d", "e"]);

    let mut out = Vec::<u8>::new();
    let mut printer = fmt.print(&mut out).unwrap();
    for rec in &records {
        printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
    }
    drop(printer);
    assert_eq!(String::from_utf8(out).unwrap(), input);
}

#[test]
fn test_roundtrip_tdf() {
    let fmt = CsvFormat::tdf();
    let input = "a\tb\tc\r\n1\t2\t3\r\n";
    let cursor = Cursor::new(input.as_bytes().to_vec());
    let mut parser = fmt.parse(cursor).unwrap();
    let records = parser.get_records().unwrap();
    assert_eq!(records[0].values(), &["a", "b", "c"]);

    let mut out = Vec::<u8>::new();
    let mut printer = fmt.print(&mut out).unwrap();
    for rec in &records {
        printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
    }
    drop(printer);
    assert_eq!(String::from_utf8(out).unwrap(), input);
}

#[test]
fn test_roundtrip_excel() {
    let fmt = CsvFormat::excel();
    let input = "a,b\r\n\"c,d\",\"e\r\nf\"\r\n";
    let cursor = Cursor::new(input.as_bytes().to_vec());
    let mut parser = fmt.parse(cursor).unwrap();
    let records = parser.get_records().unwrap();
    assert_eq!(records[0].values(), &["a", "b"]);
    assert_eq!(records[1].values(), &["c,d", "e\r\nf"]);

    let mut out = Vec::<u8>::new();
    let mut printer = fmt.print(&mut out).unwrap();
    for rec in &records {
        printer.print_record(rec.values().iter().map(|s| s.as_str())).unwrap();
    }
    drop(printer);
    assert_eq!(String::from_utf8(out).unwrap(), input);
}

// ── Parse/print convenience method tests ──────────────────────────────────────

#[test]
fn parse_convenience_creates_parser() {
    let fmt = CsvFormat::default_format();
    let input = Cursor::new("a,b,c\r\n1,2,3\r\n".as_bytes().to_vec());
    let mut parser = fmt.parse(input).unwrap();
    let rec1 = parser.next_record().unwrap().unwrap();
    assert_eq!(rec1.values(), &["a", "b", "c"]);
    let rec2 = parser.next_record().unwrap().unwrap();
    assert_eq!(rec2.values(), &["1", "2", "3"]);
    assert!(parser.next_record().unwrap().is_none());
}

#[test]
fn print_convenience_creates_printer() {
    let fmt = CsvFormat::default_format();
    let buf = Vec::<u8>::new();
    let mut printer = fmt.print(buf).unwrap();
    printer.print_record(["a", "b", "c"]).unwrap();
    let out = printer.into_inner();
    assert_eq!(String::from_utf8(out).unwrap(), "a,b,c\r\n");
}

// ── Helper used by test_quoting_modes_none_uses_escape ─────────────────────────

impl Builder {
    fn new_format_with_escape(delimiter: char, escape: char) -> Result<CsvFormat, String> {
        Builder::create()
            .set_delimiter_char(delimiter)
            .set_escape_char(escape)
            .set_quote(None)
            .set_quote_mode(Some(QuoteMode::None))
            .get()
    }
}
