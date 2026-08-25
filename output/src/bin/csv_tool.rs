use std::process;
use serde::Deserialize;
use serde_json::{json, Value};
use commons_csv::format::{Builder, CsvFormat, Predefined};
use commons_csv::duplicate_header_mode::DuplicateHeaderMode;
use commons_csv::quote_mode::QuoteMode;
use commons_csv::printer::CsvPrinter;
use commons_csv::parser::CsvParser;

/// Deserializes a JSON field that can be absent, null, or a string.
/// absent  -> None            (handled by #[serde(default)], this fn not called)
/// null    -> Some(None)
/// "str"   -> Some(Some("str"))
fn deser_nullable_string<'de, D>(d: D) -> Result<Option<Option<String>>, D::Error>
where D: serde::Deserializer<'de>
{
    // Deserialize as raw Value (not Option<Value>) so null gives Value::Null, not None
    let v = Value::deserialize(d)?;
    match v {
        Value::Null => Ok(Some(None)),
        Value::String(s) => Ok(Some(Some(s))),
        other => Ok(Some(Some(other.to_string()))),
    }
}

#[derive(Deserialize, Debug)]
struct FormatSpec {
    predefined: Option<String>,
    delimiter: Option<String>,
    #[serde(default, deserialize_with = "deser_nullable_string")]
    quote: Option<Option<String>>,
    #[serde(default, deserialize_with = "deser_nullable_string")]
    escape: Option<Option<String>>,
    comment_marker: Option<String>,
    #[serde(default, deserialize_with = "deser_nullable_string")]
    record_separator: Option<Option<String>>,
    null_string: Option<String>,
    header: Option<Vec<String>>,
    duplicate_header_mode: Option<String>,
    quote_mode: Option<String>,
    trailing_delimiter: Option<bool>,
    ignore_empty_lines: Option<bool>,
    ignore_surrounding_spaces: Option<bool>,
    ignore_header_case: Option<bool>,
    skip_header_record: Option<bool>,
    allow_missing_column_names: Option<bool>,
    trim: Option<bool>,
    lenient_eof: Option<bool>,
    trailing_data: Option<bool>,
    max_rows: Option<i64>,
}

#[derive(Deserialize, Debug)]
struct PrintInput {
    format: FormatSpec,
    records: Vec<Vec<Value>>,
    #[serde(default)]
    comment: Option<String>,
    #[serde(default)]
    comment_first: bool,
}

#[derive(Deserialize, Debug)]
struct ParseInput {
    format: FormatSpec,
    input: String,
}

fn parse_char(s: &str) -> Option<char> {
    s.chars().next()
}

fn build_format(spec: &FormatSpec) -> Result<CsvFormat, String> {
    let mut builder = if let Some(ref name) = spec.predefined {
        match Predefined::value_of(name) {
            Some(p) => Builder::from_format(p.format()),
            None => return Err(format!("Unknown predefined format: {}", name)),
        }
    } else {
        Builder::create()
    };

    if let Some(ref d) = spec.delimiter {
        builder = builder.set_delimiter_str(d);
    }
    match &spec.quote {
        None => {} // not present, keep default
        Some(None) => { builder = builder.set_quote_char_option(None); } // explicitly null
        Some(Some(q)) if q.is_empty() => { builder = builder.set_quote_char_option(None); }
        Some(Some(q)) => { builder = builder.set_quote_char(parse_char(q).unwrap()); }
    }
    match &spec.escape {
        None => {} // not present, keep default
        Some(None) => { builder = builder.set_escape_char_option(None); }
        Some(Some(e)) if e.is_empty() => { builder = builder.set_escape_char_option(None); }
        Some(Some(e)) => { builder = builder.set_escape_char(parse_char(e).unwrap()); }
    }
    if let Some(ref cm) = spec.comment_marker {
        builder = builder.set_comment_marker(parse_char(cm).unwrap());
    }
    match &spec.record_separator {
        None => {} // not present, keep default
        Some(None) => { builder = builder.set_record_separator_option(None); }
        Some(Some(rs)) => { builder = builder.set_record_separator(rs); }
    }
    if let Some(ref ns) = spec.null_string {
        builder = builder.set_null_string(ns);
    }
    if let Some(ref h) = spec.header {
        builder = builder.set_header(h.clone());
    }
    if let Some(ref dhm) = spec.duplicate_header_mode {
        let mode = match dhm.as_str() {
            "DISALLOW" => DuplicateHeaderMode::Disallow,
            "ALLOW_EMPTY" => DuplicateHeaderMode::AllowEmpty,
            "ALLOW_ALL" => DuplicateHeaderMode::AllowAll,
            other => return Err(format!("Unknown duplicate_header_mode: {}", other)),
        };
        builder = builder.set_duplicate_header_mode(mode);
    }
    if let Some(ref qm) = spec.quote_mode {
        let mode = match qm.as_str() {
            "ALL" => QuoteMode::All,
            "ALL_NON_NULL" => QuoteMode::AllNonNull,
            "MINIMAL" => QuoteMode::Minimal,
            "NON_NUMERIC" => QuoteMode::NonNumeric,
            "NONE" => QuoteMode::None,
            other => return Err(format!("Unknown quote_mode: {}", other)),
        };
        builder = builder.set_quote_mode(mode);
    }
    if let Some(v) = spec.trailing_delimiter { builder = builder.set_trailing_delimiter(v); }
    if let Some(v) = spec.ignore_empty_lines { builder = builder.set_ignore_empty_lines(v); }
    if let Some(v) = spec.ignore_surrounding_spaces { builder = builder.set_ignore_surrounding_spaces(v); }
    if let Some(v) = spec.ignore_header_case { builder = builder.set_ignore_header_case(v); }
    if let Some(v) = spec.skip_header_record { builder = builder.set_skip_header_record(v); }
    if let Some(v) = spec.allow_missing_column_names { builder = builder.set_allow_missing_column_names(v); }
    if let Some(v) = spec.trim { builder = builder.set_trim(v); }
    if let Some(v) = spec.lenient_eof { builder = builder.set_lenient_eof(v); }
    if let Some(v) = spec.trailing_data { builder = builder.set_trailing_data(v); }
    if let Some(v) = spec.max_rows { builder = builder.set_max_rows(v); }

    builder.build().map_err(|e| e.to_string())
}

fn run_bench_parse() -> Result<String, String> {
    const B: usize = 500;
    const R: usize = 7;

    let input: ParseInput = serde_json::from_reader(std::io::stdin())
        .map_err(|e| format!("Invalid JSON input: {}", e))?;

    let format = build_format(&input.format)?;
    let input_bytes: Vec<u8> = input.input.into_bytes();

    // Warm-up: one full parse, discard result
    {
        let cursor = std::io::Cursor::new(input_bytes.clone());
        let mut parser = CsvParser::new(cursor, format.clone())
            .map_err(|e| e.to_string())?;
        loop {
            match parser.next_record() {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    let mut samples_ms = [0f64; R];

    for i in 0..R {
        let start = std::time::Instant::now();
        for _ in 0..B {
            let bytes = input_bytes.clone();
            let cursor = std::io::Cursor::new(bytes);
            let mut parser = CsvParser::new(cursor, format.clone())
                .map_err(|e| e.to_string())?;
            loop {
                match parser.next_record() {
                    Ok(Some(_)) => {}
                    Ok(None) => break,
                    Err(e) => return Err(e.to_string()),
                }
            }
        }
        let elapsed = start.elapsed();
        samples_ms[i] = elapsed.as_secs_f64() * 1000.0 / (B as f64);
    }

    // Compute median (R=7, index 3)
    let mut sorted = samples_ms;
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let candidate_ms = sorted[R / 2];

    let samples_vec: Vec<f64> = samples_ms.to_vec();
    let output = serde_json::json!({
        "candidate_ms": candidate_ms,
        "samples_ms": samples_vec,
        "iterations": 7,
        "inner_iterations": 500,
        "process_model": "in_process_amortized",
        "spawn_floor_ms": 0,
        "spawns_per_measurement": 1,
    });

    Ok(serde_json::to_string(&output).map_err(|e| e.to_string())?)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: csv_tool <parse|print|bench-parse>");
        process::exit(1);
    }

    let result = match args[1].as_str() {
        "parse" => run_parse(),
        "print" => run_print(),
        "bench-parse" => run_bench_parse(),
        other => {
            eprintln!("Unknown subcommand: {}", other);
            process::exit(1);
        }
    };

    match result {
        Ok(output) => println!("{}", output),
        Err(e) => println!("{}", json!({"error": e})),
    }
}

fn print_record_values(printer: &mut CsvPrinter<&mut Vec<u8>>, record: &[Value], is_non_numeric: bool) -> Result<(), String> {
    for value in record {
        match value {
            Value::Null => printer.print_null().map_err(|e| e.to_string())?,
            Value::Number(n) if is_non_numeric => {
                printer.print_raw(&n.to_string()).map_err(|e| e.to_string())?;
            }
            Value::Number(n) => printer.print(&n.to_string()).map_err(|e| e.to_string())?,
            Value::String(s) => printer.print(s).map_err(|e| e.to_string())?,
            Value::Bool(b) => printer.print(&b.to_string()).map_err(|e| e.to_string())?,
            other => printer.print(&other.to_string()).map_err(|e| e.to_string())?,
        }
    }
    printer.end_record().map_err(|e| e.to_string())?;
    Ok(())
}

fn run_print() -> Result<String, String> {
    let input: PrintInput = serde_json::from_reader(std::io::stdin())
        .map_err(|e| format!("Invalid JSON input: {}", e))?;

    let format = build_format(&input.format)?;
    let is_non_numeric = format.quote_mode() == Some(QuoteMode::NonNumeric);

    let mut buf: Vec<u8> = Vec::new();

    {
        let mut printer = CsvPrinter::new(&mut buf, format)
            .map_err(|e| e.to_string())?;

        // Print comment before records if comment_first
        if input.comment_first {
            if let Some(ref comment) = input.comment {
                printer.print_comment(comment).map_err(|e| e.to_string())?;
            }
        }

        for record in &input.records {
            print_record_values(&mut printer, record, is_non_numeric)?;
        }

        // Print comment after records if not comment_first
        if !input.comment_first {
            if let Some(ref comment) = input.comment {
                printer.print_comment(comment).map_err(|e| e.to_string())?;
            }
        }
    }

    let output = String::from_utf8(buf)
        .map_err(|e| format!("UTF-8 error: {}", e))?;

    Ok(serde_json::to_string(&json!({"output": output}))
        .map_err(|e| e.to_string())?)
}

fn run_parse() -> Result<String, String> {
    let input: ParseInput = serde_json::from_reader(std::io::stdin())
        .map_err(|e| format!("Invalid JSON input: {}", e))?;

    let format = build_format(&input.format)?;

    let cursor = std::io::Cursor::new(input.input.into_bytes());
    let mut parser = CsvParser::new(cursor, format)
        .map_err(|e| e.to_string())?;

    let mut records_json: Vec<Value> = Vec::new();

    loop {
        match parser.next_record() {
            Ok(Some(rec)) => {
                let values: Vec<Value> = rec.values().iter().map(|v| {
                    match v {
                        Some(s) => Value::String(s.clone()),
                        None => Value::Null,
                    }
                }).collect();
                records_json.push(json!({
                    "values": values,
                    "comment": rec.comment(),
                    "record_number": rec.record_number(),
                }));
            }
            Ok(None) => break,
            Err(e) => return Err(e.to_string()),
        }
    }

    let hnames = parser.header_names();
    let header_names_json: Value = if hnames.is_empty() {
        Value::Null
    } else {
        Value::Array(hnames.iter().map(|s| Value::String(s.clone())).collect())
    };

    let output = json!({
        "records": records_json,
        "header_names": header_names_json,
    });

    Ok(serde_json::to_string(&output).map_err(|e| e.to_string())?)
}
