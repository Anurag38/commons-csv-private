use commons_csv::csv_format::CsvFormat;
use commons_csv::csv_parser::CsvParser;
use commons_csv::csv_printer::CsvPrinter;
use std::io::Cursor;

// ---- helpers ----

fn parse_all(input: &str, fmt: CsvFormat) -> Vec<Vec<String>> {
    let mut parser = CsvParser::new(Cursor::new(input.as_bytes().to_vec()), fmt).unwrap();
    parser
        .get_records()
        .unwrap()
        .into_iter()
        .map(|r| {
            r.values()
                .iter()
                .map(|v| v.clone().unwrap_or_default())
                .collect()
        })
        .collect()
}

fn print_records_to_string(records: &[Vec<String>], fmt: CsvFormat) -> String {
    use std::sync::{Arc, Mutex};
    struct SharedBuf(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for SharedBuf {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let data = Arc::new(Mutex::new(Vec::<u8>::new()));
    let data2 = data.clone();
    let mut printer = CsvPrinter::new(Box::new(SharedBuf(data)), fmt).unwrap();
    for row in records {
        printer.print_record_str_slice(row).unwrap();
    }
    printer.flush().unwrap();
    drop(printer);
    let bytes = data2.lock().unwrap().clone();
    String::from_utf8(bytes).unwrap()
}

// ---- Test 1: parse multi-record CSV with complex quoting ----

/// Parse a multi-record CSV string that contains:
///   - a field with an embedded comma
///   - a field with an embedded newline
///   - a field with a doubled quote (RFC4180 escape)
/// Then assert field values and record count.
#[test]
fn test_parse_and_iterate() {
    // Record 1: plain fields
    // Record 2: embedded comma in quotes, plain field
    // Record 3: embedded newline in quotes, doubled quote in quotes
    let input = "plain1,plain2,plain3\r\n\"embedded,comma\",second,third\r\n\"embedded\nnewline\",\"say \"\"hi\"\"\",last\r\n";

    let fmt = CsvFormat::rfc4180();
    let mut parser = CsvParser::new(Cursor::new(input.as_bytes().to_vec()), fmt).unwrap();
    let records = parser.get_records().unwrap();

    assert_eq!(records.len(), 3, "expected 3 records");

    // Record 0
    assert_eq!(records[0].get(0), Some("plain1"));
    assert_eq!(records[0].get(1), Some("plain2"));
    assert_eq!(records[0].get(2), Some("plain3"));

    // Record 1: embedded comma
    assert_eq!(records[1].get(0), Some("embedded,comma"));
    assert_eq!(records[1].get(1), Some("second"));
    assert_eq!(records[1].get(2), Some("third"));

    // Record 2: embedded newline + doubled quote
    assert_eq!(records[2].get(0), Some("embedded\nnewline"));
    assert_eq!(records[2].get(1), Some("say \"hi\""));
    assert_eq!(records[2].get(2), Some("last"));

    // Verify record numbers are 1-based and sequential
    assert_eq!(records[0].get_record_number(), 1);
    assert_eq!(records[1].get_record_number(), 2);
    assert_eq!(records[2].get_record_number(), 3);
}

// ---- Test 2: roundtrip fidelity ----

/// Parse records, print them back, re-parse, and assert the field values match.
#[test]
fn test_roundtrip_fidelity() {
    let input = "alpha,beta,gamma\r\n\"has,comma\",plain,\"has \"\"quote\"\"\"\r\n\"multi\nline\",middle,end\r\n";

    let fmt = CsvFormat::rfc4180();

    // First parse
    let original: Vec<Vec<String>> = parse_all(input, fmt.clone());
    assert_eq!(original.len(), 3);

    // Print original records back
    let printed = print_records_to_string(&original, fmt.clone());

    // Re-parse the printed output
    let reparsed: Vec<Vec<String>> = parse_all(&printed, fmt.clone());

    // Assert field-level equality
    assert_eq!(
        original, reparsed,
        "roundtrip failed: original={:?} reparsed={:?}",
        original, reparsed
    );
}

// ---- Test 3: EXCEL format produces documented output ----

/// Excel format: comma-delimited, CRLF record separator, ignore_empty_lines=false,
/// allow_missing_column_names=true.
/// Verify that printing with EXCEL format produces the expected output.
#[test]
fn test_excel_format_output() {
    let fmt = CsvFormat::excel();

    // Excel uses comma delimiter
    assert_eq!(fmt.get_delimiter(), ',');
    // Excel uses CRLF record separator
    assert_eq!(fmt.get_record_separator(), Some("\r\n"));
    // Excel does not ignore empty lines
    assert!(!fmt.get_ignore_empty_lines());
    // Excel allows missing column names
    assert!(fmt.get_allow_missing_column_names());

    let rows = vec![
        vec!["Name".to_string(), "City".to_string()],
        vec!["Alice".to_string(), "New York".to_string()],
        vec!["Bob".to_string(), "\"Quote City\"".to_string()],
    ];

    let output = print_records_to_string(&rows, fmt);
    assert_eq!(output, "Name,City\r\nAlice,New York\r\nBob,\"\"\"Quote City\"\"\"\r\n");
}

// ---- Test 4: TDF (Tab-Delimited Format) produces documented output ----

/// TDF: tab delimiter, double-quote char, CRLF separator, ignore_surrounding_spaces=true.
#[test]
fn test_tdf_format_output() {
    let fmt = CsvFormat::tdf();

    // TDF uses tab delimiter
    assert_eq!(fmt.get_delimiter(), '\t');
    // TDF uses CRLF record separator (same as DEFAULT)
    assert_eq!(fmt.get_record_separator(), Some("\r\n"));
    // TDF ignores surrounding spaces
    assert!(fmt.get_ignore_surrounding_spaces());
    // TDF uses double-quote
    assert_eq!(fmt.get_quote_character(), Some('"'));

    let rows = vec![
        vec!["col1".to_string(), "col2".to_string(), "col3".to_string()],
        vec!["a".to_string(), "b\tc".to_string(), "d".to_string()],
    ];

    let output = print_records_to_string(&rows, fmt);
    // col2 in row 2 contains a tab → must be quoted
    assert_eq!(output, "col1\tcol2\tcol3\r\na\t\"b\tc\"\td\r\n");
}

// ---- Test 5: DEFAULT format with ignore_empty_lines=true ----

/// DEFAULT format skips empty lines on parse.
#[test]
fn test_default_format_ignores_empty_lines() {
    let input = "a,b\r\n\r\nc,d\r\n";
    let records = parse_all(input, CsvFormat::default_format());
    // empty line in the middle should be skipped
    assert_eq!(records.len(), 2);
    assert_eq!(records[0], vec!["a", "b"]);
    assert_eq!(records[1], vec!["c", "d"]);
}

// ---- Test 6: into_iter API works end-to-end ----

/// Verify that CsvParser can be used as an iterator.
#[test]
fn test_parser_into_iter() {
    let input = "x,y\r\n1,2\r\n3,4\r\n";
    let fmt = CsvFormat::rfc4180();
    let parser = CsvParser::new(Cursor::new(input.as_bytes().to_vec()), fmt).unwrap();
    let records: Vec<_> = parser.into_iter().map(|r| r.unwrap()).collect();
    assert_eq!(records.len(), 3);
    assert_eq!(records[0].get(0), Some("x"));
    assert_eq!(records[2].get(1), Some("4"));
}
