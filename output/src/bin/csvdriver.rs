//! Differential-oracle driver for the Apache Commons CSV → Rust port.
//!
//! Protocol (matches RefDriver.java byte-for-byte):
//!   Usage: csvdriver <cases.jsonl>
//!   Reads one JSON case object per line, writes one JSON result per line to stdout.
//!   Blank lines are skipped.

use std::env;
use std::fs;
use std::io::{self, Write};

use commons_csv::{
    CSVFormat, CSVParser, CSVPrinter, DuplicateHeaderMode, Predefined, QuoteMode,
};
use encoding_rs::Encoding;
use serde_json::{json, Value};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: csvdriver <cases.jsonl>");
        std::process::exit(1);
    }

    let path = &args[1];
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to read {}: {}", path, e);
            std::process::exit(1);
        }
    };

    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let case: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Failed to parse case JSON: {}", e);
                continue;
            }
        };

        let id = case["id"].as_str().unwrap_or("").to_string();
        let op = case["op"].as_str().unwrap_or("");

        let result = match op {
            "parse" => do_parse(&case),
            "format" => do_format(&case),
            "print" => do_print(&case),
            _ => Err(format!("IllegalArgumentException: unknown op: {}", op)),
        };

        let output = match result {
            Ok(mut v) => {
                v["id"] = json!(id);
                v
            }
            Err(msg) => {
                json!({ "id": id, "ok": false, "error": msg })
            }
        };

        let serialized = serde_json::to_string(&output).unwrap_or_else(|_| "{}".to_string());
        writeln!(out, "{}", serialized).unwrap();
    }
}

/// Build a CSVFormat from a FormatSpec JSON object.
fn build_format(f: Option<&Value>) -> Result<CSVFormat, String> {
    let base = if let Some(preset_str) = f.and_then(|v| v["preset"].as_str()) {
        Predefined::from_name(preset_str)
            .map(|p| p.get_format())
            .map_err(|_| format!("IllegalArgumentException: unknown preset: {}", preset_str))?
    } else {
        CSVFormat::default_format()
    };

    let f = match f {
        Some(v) if v.is_object() => v,
        _ => return Ok(base),
    };

    let mut b = base.builder();

    if let Some(delim) = f["delimiter"].as_str() {
        b = b.set_delimiter(delim);
    }
    // quote
    if f["quoteNull"].as_bool().unwrap_or(false) {
        b = b.set_quote(None);
    } else if let Some(q) = f["quote"].as_str() {
        b = b.set_quote(q.chars().next());
    }
    // escape
    if f["escapeNull"].as_bool().unwrap_or(false) {
        b = b.set_escape(None);
    } else if let Some(e) = f["escape"].as_str() {
        b = b.set_escape(e.chars().next());
    }
    // commentMarker
    if f["commentNull"].as_bool().unwrap_or(false) {
        b = b.set_comment_marker(None);
    } else if let Some(c) = f["commentMarker"].as_str() {
        b = b.set_comment_marker(c.chars().next());
    }
    if let Some(rs) = f["recordSeparator"].as_str() {
        b = b.set_record_separator(Some(rs));
    }
    if let Some(ns) = f["nullString"].as_str() {
        b = b.set_null_string(Some(ns));
    }
    if let Some(qm) = f["quoteMode"].as_str() {
        let mode = parse_quote_mode(qm)?;
        b = b.set_quote_mode(Some(mode));
    }
    if let Some(dhm) = f["duplicateHeaderMode"].as_str() {
        let mode = parse_duplicate_header_mode(dhm)?;
        b = b.set_duplicate_header_mode(mode);
    }
    // header
    if f["headerFromFirst"].as_bool().unwrap_or(false) {
        b = b.set_header(Some(vec![]));
    } else if let Some(header_arr) = f["header"].as_array() {
        let headers: Vec<Option<String>> = header_arr
            .iter()
            .map(|v| if v.is_null() { None } else { v.as_str().map(|s| s.to_string()) })
            .collect();
        b = b.set_header(Some(headers));
    }
    // booleans
    macro_rules! set_bool {
        ($field:expr, $method:ident) => {
            if let Some(v) = f[$field].as_bool() {
                b = b.$method(v);
            }
        };
    }
    set_bool!("skipHeaderRecord", set_skip_header_record);
    set_bool!("ignoreSurroundingSpaces", set_ignore_surrounding_spaces);
    set_bool!("ignoreEmptyLines", set_ignore_empty_lines);
    set_bool!("ignoreHeaderCase", set_ignore_header_case);
    set_bool!("trim", set_trim);
    set_bool!("trailingDelimiter", set_trailing_delimiter);
    set_bool!("allowMissingColumnNames", set_allow_missing_column_names);
    set_bool!("lenientEof", set_lenient_eof);
    set_bool!("trailingData", set_trailing_data);
    set_bool!("autoFlush", set_auto_flush);

    b.get().map_err(|e| e.to_string())
}

fn parse_quote_mode(s: &str) -> Result<QuoteMode, String> {
    match s {
        "ALL" => Ok(QuoteMode::All),
        "ALL_NON_NULL" => Ok(QuoteMode::AllNonNull),
        "MINIMAL" => Ok(QuoteMode::Minimal),
        "NON_NUMERIC" => Ok(QuoteMode::NonNumeric),
        "NONE" => Ok(QuoteMode::None_),
        _ => Err(format!("IllegalArgumentException: unknown quoteMode: {}", s)),
    }
}

fn parse_duplicate_header_mode(s: &str) -> Result<DuplicateHeaderMode, String> {
    match s {
        "ALLOW_ALL" => Ok(DuplicateHeaderMode::AllowAll),
        "ALLOW_EMPTY" => Ok(DuplicateHeaderMode::AllowEmpty),
        "DISALLOW" => Ok(DuplicateHeaderMode::Disallow),
        _ => Err(format!("IllegalArgumentException: unknown duplicateHeaderMode: {}", s)),
    }
}

fn do_parse(case: &Value) -> Result<Value, String> {
    let fmt = build_format(case.get("format"))?;
    let input = case["input"].as_str().unwrap_or("");

    let track_bytes = case
        .get("format")
        .and_then(|f| f["trackBytes"].as_bool())
        .unwrap_or(false);
    let charset = case
        .get("format")
        .and_then(|f| f["charset"].as_str())
        .unwrap_or("UTF-8");

    // Encode input string using the specified charset so the parser sees the right bytes.
    // The JSON input is always a Unicode string; we must re-encode it to the target charset
    // so that charset-aware byte positions and character decoding are correct.
    let input_bytes: Vec<u8> = if charset.eq_ignore_ascii_case("UTF-8") || charset.eq_ignore_ascii_case("utf8") {
        input.as_bytes().to_vec()
    } else {
        let encoding = Encoding::for_label(charset.as_bytes()).unwrap_or(encoding_rs::UTF_8);
        let (encoded, _, _) = encoding.encode(input);
        encoded.into_owned()
    };

    let mut parser = CSVParser::builder()
        .set_format(fmt.clone())
        .set_reader(io::Cursor::new(input_bytes))
        .set_track_bytes(track_bytes)
        .set_charset(charset)
        .get()
        .map_err(|e| e.to_string())?;

    let mut records_json = Vec::new();
    for record_result in parser.records() {
        let r = record_result.map_err(|e| e.to_string())?;
        let values: Vec<Value> = r
            .values()
            .iter()
            .map(|v| match v {
                None => Value::Null,
                Some(s) => Value::String(s.clone()),
            })
            .collect();
        let comment = match r.get_comment() {
            None => Value::Null,
            Some(c) => Value::String(c.to_string()),
        };
        records_json.push(json!({
            "values": values,
            "comment": comment,
            "recordNumber": r.get_record_number(),
            "characterPosition": r.get_character_position(),
            "bytePosition": r.get_byte_position(),
        }));
    }

    let header_names_val = match parser.get_header_names() {
        None => Value::Null,
        Some(hn) => Value::Array(hn.iter().map(|s| Value::String(s.clone())).collect()),
    };

    let header_map_val = match parser.get_header_map() {
        None => Value::Null,
        Some(hm) => {
            let mut obj = serde_json::Map::new();
            for (k, v) in hm {
                obj.insert(k.clone(), json!(*v));
            }
            Value::Object(obj)
        }
    };

    let first_eol = match parser.get_first_end_of_line() {
        None => Value::Null,
        Some(s) => Value::String(s.to_string()),
    };
    let header_comment = match parser.get_header_comment() {
        None => Value::Null,
        Some(s) => Value::String(s.to_string()),
    };
    let trailer_comment = match parser.get_trailer_comment() {
        None => Value::Null,
        Some(s) => Value::String(s.to_string()),
    };

    Ok(json!({
        "ok": true,
        "records": records_json,
        "headerNames": header_names_val,
        "headerMap": header_map_val,
        "firstEndOfLine": first_eol,
        "headerComment": header_comment,
        "trailerComment": trailer_comment,
    }))
}

fn do_format(case: &Value) -> Result<Value, String> {
    let fmt = build_format(case.get("format"))?;
    let values_arr = case["values"]
        .as_array()
        .ok_or("IllegalArgumentException: missing values array")?;
    let values: Vec<Option<&str>> = values_arr
        .iter()
        .map(|v| if v.is_null() { None } else { v.as_str() })
        .collect();
    let output = fmt.format(&values).map_err(|e| e.to_string())?;
    Ok(json!({ "ok": true, "output": output }))
}

fn do_print(case: &Value) -> Result<Value, String> {
    let fmt = build_format(case.get("format"))?;
    let rows = case["records"]
        .as_array()
        .ok_or("IllegalArgumentException: missing records array")?;

    let mut buf = Vec::new();
    let mut printer = CSVPrinter::new(&mut buf, fmt).map_err(|e| e.to_string())?;
    for row_val in rows {
        let row = row_val
            .as_array()
            .ok_or("IllegalArgumentException: record is not an array")?;
        let values: Vec<Option<&str>> = row
            .iter()
            .map(|v| if v.is_null() { None } else { v.as_str() })
            .collect();
        printer
            .print_record(&values)
            .map_err(|e| e.to_string())?;
    }
    printer.flush().map_err(|e| e.to_string())?;
    drop(printer);

    let output = String::from_utf8(buf)
        .map_err(|e| format!("IOException: {}", e))?;
    Ok(json!({ "ok": true, "output": output }))
}
