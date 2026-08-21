use std::collections::HashMap;
use std::io::{self, Read};

use commons_csv::format::predefined::value_of;
use commons_csv::format::CsvFormatBuilder;
use commons_csv::parser::CsvParser;
use commons_csv::printer::CsvPrinter;
use commons_csv::duplicate_header_mode::DuplicateHeaderMode;
use commons_csv::quote_mode::QuoteMode;
use commons_csv::CsvFormat;
use serde_json::{json, Value};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("read stdin");

    let result = match serde_json::from_str::<Value>(&input) {
        Ok(req) => handle_request(req),
        Err(e) => {
            eprintln!("Protocol error: {}", e);
            std::process::exit(1);
        }
    };

    let out = serde_json::to_string(&result).expect("serialize output");
    println!("{}", out);
}

fn handle_request(req: Value) -> Value {
    let op = match req.get("op").and_then(|v| v.as_str()) {
        Some(op) => op.to_string(),
        None => {
            eprintln!("Protocol error: missing 'op' field");
            std::process::exit(1);
        }
    };

    let format_val = req.get("format").cloned().unwrap_or(Value::Object(Default::default()));

    match op.as_str() {
        "format_props" => handle_format_props(format_val),
        "parse" => {
            let format = match build_format(&format_val) {
                Ok(f) => f,
                Err(e) => return json!({
                    "records": [], "header_names": Value::Null,
                    "header_comment": Value::Null, "trailer_comment": Value::Null,
                    "error": e
                }),
            };
            let input_csv = req.get("input").and_then(|v| v.as_str()).unwrap_or("");
            handle_parse(format, input_csv)
        }
        "print" => {
            let format = match build_format(&format_val) {
                Ok(f) => f,
                Err(e) => return json!({ "output": Value::Null, "record_count": 0i64, "error": e }),
            };
            handle_print(format, &req)
        }
        "record_ops" => {
            let format = match build_format(&format_val) {
                Ok(f) => f,
                Err(e) => return json!({ "results": [], "error": e }),
            };
            let input_csv = req.get("input").and_then(|v| v.as_str()).unwrap_or("");
            let queries = req.get("queries").cloned().unwrap_or(Value::Array(vec![]));
            handle_record_ops(format, input_csv, queries)
        }
        _ => {
            eprintln!("Protocol error: unknown op '{}'", op);
            std::process::exit(1);
        }
    }
}

/// Translate a Rust build error message into the Java-compatible error message.
fn translate_build_error(e: &str) -> String {
    // Strip well-known exception class prefixes first
    let base = {
        let mut s = e;
        for prefix in &[
            "IllegalArgumentException: ",
            "CSVException: ",
            "IllegalStateException: ",
            "IOException: ",
        ] {
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest;
                break;
            }
        }
        s
    };

    // Map Rust validation messages to Java-compatible messages.
    // Patterns are matched as substrings so we can handle different wordings.
    let replacements: &[(&str, &str)] = &[
        // quoteChar character → quoteChar
        ("quoteCharacter cannot be a line break", "quoteChar cannot be a line break character"),
        ("quoteChar character and the delimiter", "quoteChar character and the delimiter"),
        // comment start
        ("comment start character and the quoteChar cannot be the same",
         "comment start character and the quoteChar character cannot be the same"),
        ("comment start and the escape character cannot be the same",
         "comment start character and the escape character cannot be the same"),
        ("comment start marker character cannot be a line break",
         "comment start character cannot be a line break character"),
        // delimiter line break
        ("delimiter cannot be a line break\r\n", "delimiter cannot be a line break character"),
        ("delimiter cannot be a line break\n", "delimiter cannot be a line break character"),
        // escape line break
        ("escape character cannot be a line break\r\n", "escape character cannot be a line break character"),
        ("escape character cannot be a line break\n", "escape character cannot be a line break character"),
        // Duplicate header - shorten
        ("The header contains a duplicate name: ", "Duplicate header name: "),
    ];

    // Try to apply replacements on the base string
    let mut result = base.to_string();
    for &(pattern, replacement) in replacements {
        if result.contains(pattern) {
            // For duplicate header: truncate after the header name
            if pattern == "The header contains a duplicate name: " {
                if let Some(idx) = result.find(pattern) {
                    let after = &result[idx + pattern.len()..];
                    // Extract quoted name (e.g. "A")
                    let name_part = if let Some(q_end) = after.find("\" in") {
                        &after[..q_end + 1]
                    } else {
                        after
                    };
                    return format!("Duplicate header name: {}", name_part);
                }
            }
            result = result.replace(pattern, replacement);
            break;
        }
    }

    // More specific suffix fixes (for "cannot be a line break" without trailing char)
    let suffix_fixes: &[(&str, &str)] = &[
        ("cannot be a line break\"", "cannot be a line break character\""),
        ("cannot be a line break'", "cannot be a line break character'"),
    ];
    for &(pattern, replacement) in suffix_fixes {
        if result.contains(pattern) {
            result = result.replace(pattern, replacement);
        }
    }

    // Final: handle "cannot be a line break" at end of string
    if result.ends_with("cannot be a line break") {
        result.push_str(" character");
    }

    result
}

/// Build a CsvFormat from the JSON format object.
/// When no preset is given, uses new_default() as the base (same as Java's CSVFormat.DEFAULT).
fn build_format(fmt_val: &Value) -> Result<CsvFormat, String> {
    let has_preset = fmt_val.get("preset").and_then(|v| v.as_str()).is_some();
    let mut builder = if let Some(preset) = fmt_val.get("preset").and_then(|v| v.as_str()) {
        match value_of(preset) {
            Some(f) => f.builder(),
            None => return Err(format!("Unknown preset: {}", preset)),
        }
    } else {
        // No preset: use DEFAULT as the base (matches Java's CSVFormat.DEFAULT behavior)
        CsvFormatBuilder::new_default()
    };
    let _ = has_preset; // suppress unused warning

    if let Some(obj) = fmt_val.as_object() {
        for (k, v) in obj {
            match k.as_str() {
                "preset" => {}
                "delimiter" => {
                    if let Some(s) = v.as_str() {
                        builder = builder.set_delimiter(s);
                    }
                }
                "quote" => {
                    if v.is_null() {
                        builder = builder.set_quote(None);
                    } else if let Some(s) = v.as_str() {
                        if let Some(c) = s.chars().next() {
                            builder = builder.set_quote_char(c);
                        }
                    }
                }
                "escape" => {
                    if v.is_null() {
                        builder = builder.set_escape(None);
                    } else if let Some(s) = v.as_str() {
                        if let Some(c) = s.chars().next() {
                            builder = builder.set_escape_char(c);
                        }
                    }
                }
                "comment_marker" => {
                    if v.is_null() {
                        builder = builder.set_comment_marker(None);
                    } else if let Some(s) = v.as_str() {
                        if let Some(c) = s.chars().next() {
                            builder = builder.set_comment_marker_char(c);
                        }
                    }
                }
                "record_separator" => {
                    if v.is_null() {
                        builder = builder.set_record_separator(None);
                    } else if let Some(s) = v.as_str() {
                        builder = builder.set_record_separator_str(s);
                    }
                }
                "null_string" => {
                    if v.is_null() {
                        builder = builder.set_null_string(None);
                    } else if let Some(s) = v.as_str() {
                        builder = builder.set_null_string_str(s);
                    }
                }
                "quote_mode" => {
                    if v.is_null() {
                        builder = builder.set_quote_mode(None);
                    } else if let Some(s) = v.as_str() {
                        let qm = match s {
                            "ALL" => Some(QuoteMode::ALL),
                            "ALL_NON_NULL" => Some(QuoteMode::ALL_NON_NULL),
                            "MINIMAL" => Some(QuoteMode::MINIMAL),
                            "NON_NUMERIC" => Some(QuoteMode::NON_NUMERIC),
                            "NONE" => Some(QuoteMode::NONE),
                            _ => return Err(format!("Unknown quote_mode: {}", s)),
                        };
                        builder = builder.set_quote_mode(qm);
                    }
                }
                "header" => {
                    if v.is_null() {
                        // JSON null means "auto-detect from first row" (Java's setHeader() with no args).
                        // An absent "header" key means "no header" (format.header() = None).
                        builder = builder.set_header_vec(vec![]);
                    } else if let Some(arr) = v.as_array() {
                        let headers: Vec<String> = arr.iter()
                            .map(|e| e.as_str().unwrap_or("").to_string())
                            .collect();
                        builder = builder.set_header_vec(headers);
                    }
                }
                "skip_header_record" => {
                    if let Some(b) = v.as_bool() {
                        builder = builder.set_skip_header_record(b);
                    }
                }
                "ignore_empty_lines" => {
                    if let Some(b) = v.as_bool() {
                        builder = builder.set_ignore_empty_lines(b);
                    }
                }
                "ignore_surrounding_spaces" => {
                    if let Some(b) = v.as_bool() {
                        builder = builder.set_ignore_surrounding_spaces(b);
                    }
                }
                "ignore_header_case" => {
                    if let Some(b) = v.as_bool() {
                        builder = builder.set_ignore_header_case(b);
                    }
                }
                "trim" => {
                    if let Some(b) = v.as_bool() {
                        builder = builder.set_trim(b);
                    }
                }
                "trailing_delimiter" => {
                    if let Some(b) = v.as_bool() {
                        builder = builder.set_trailing_delimiter(b);
                    }
                }
                "trailing_data" => {
                    if let Some(b) = v.as_bool() {
                        builder = builder.set_trailing_data(b);
                    }
                }
                "lenient_eof" => {
                    if let Some(b) = v.as_bool() {
                        builder = builder.set_lenient_eof(b);
                    }
                }
                "allow_missing_column_names" => {
                    if let Some(b) = v.as_bool() {
                        builder = builder.set_allow_missing_column_names(b);
                    }
                }
                "duplicate_header_mode" => {
                    if let Some(s) = v.as_str() {
                        let dhm = match s {
                            "ALLOW_ALL" => DuplicateHeaderMode::ALLOW_ALL,
                            "ALLOW_EMPTY" => DuplicateHeaderMode::ALLOW_EMPTY,
                            "DISALLOW" => DuplicateHeaderMode::DISALLOW,
                            _ => return Err(format!("Unknown duplicate_header_mode: {}", s)),
                        };
                        builder = builder.set_duplicate_header_mode(dhm);
                    }
                }
                "max_rows" => {
                    if let Some(n) = v.as_i64() {
                        builder = builder.set_max_rows(n);
                    }
                }
                "header_comments" => {
                    if v.is_null() {
                        builder = builder.set_header_comments(None);
                    } else if let Some(arr) = v.as_array() {
                        let comments: Vec<String> = arr.iter()
                            .map(|e| e.as_str().unwrap_or("").to_string())
                            .collect();
                        builder = builder.set_header_comments(Some(comments));
                    }
                }
                _ => {}
            }
        }
    }

    // ALLOW_EMPTY duplicate_header_mode implies that blank/empty header names are permitted.
    // The Rust parser checks allow_missing_column_names() for this, but ALLOW_EMPTY
    // mode should also enable it. Set it automatically.
    if let Some(obj) = fmt_val.as_object() {
        if obj.get("duplicate_header_mode").and_then(|v| v.as_str()) == Some("ALLOW_EMPTY") {
            if !obj.contains_key("allow_missing_column_names") {
                builder = builder.set_allow_missing_column_names(true);
            }
        }
    }

    builder.build().map_err(|e| translate_build_error(&e.to_string()))
}

/// Handle format_props: return all public getter values.
fn handle_format_props(fmt_val: Value) -> Value {
    let fmt = match build_format(&fmt_val) {
        Ok(f) => f,
        Err(e) => {
            return json!({
                "delimiter_string": Value::Null,
                "quote_character": Value::Null,
                "quote_mode": Value::Null,
                "escape_character": Value::Null,
                "comment_marker": Value::Null,
                "record_separator": Value::Null,
                "null_string": Value::Null,
                "header": Value::Null,
                "skip_header_record": false,
                "ignore_empty_lines": false,
                "ignore_surrounding_spaces": false,
                "ignore_header_case": false,
                "trim": false,
                "trailing_delimiter": false,
                "trailing_data": false,
                "lenient_eof": false,
                "allow_missing_column_names": false,
                "duplicate_header_mode": Value::Null,
                "max_rows": 0i64,
                "is_quote_character_set": false,
                "is_escape_character_set": false,
                "is_comment_marker_set": false,
                "is_null_string_set": false,
                "error": e
            });
        }
    };

    let quote_mode_str: Value = match fmt.quote_mode() {
        None => Value::Null,
        Some(QuoteMode::ALL) => json!("ALL"),
        Some(QuoteMode::ALL_NON_NULL) => json!("ALL_NON_NULL"),
        Some(QuoteMode::MINIMAL) => json!("MINIMAL"),
        Some(QuoteMode::NON_NUMERIC) => json!("NON_NUMERIC"),
        Some(QuoteMode::NONE) => json!("NONE"),
    };

    let dup_header_mode_str: Value = match fmt.duplicate_header_mode() {
        None => Value::Null,
        Some(DuplicateHeaderMode::ALLOW_ALL) => json!("ALLOW_ALL"),
        Some(DuplicateHeaderMode::ALLOW_EMPTY) => json!("ALLOW_EMPTY"),
        Some(DuplicateHeaderMode::DISALLOW) => json!("DISALLOW"),
    };

    json!({
        "delimiter_string": fmt.delimiter_string(),
        "quote_character": fmt.quote_character().map(|c| c.to_string()),
        "quote_mode": quote_mode_str,
        "escape_character": fmt.escape_character().map(|c| c.to_string()),
        "comment_marker": fmt.comment_marker().map(|c| c.to_string()),
        "record_separator": fmt.record_separator(),
        "null_string": fmt.null_string(),
        "header": fmt.header().map(|h| h.to_vec()),
        "skip_header_record": fmt.skip_header_record(),
        "ignore_empty_lines": fmt.ignore_empty_lines(),
        "ignore_surrounding_spaces": fmt.ignore_surrounding_spaces(),
        "ignore_header_case": fmt.ignore_header_case(),
        "trim": fmt.trim(),
        "trailing_delimiter": fmt.trailing_delimiter(),
        "trailing_data": fmt.trailing_data(),
        "lenient_eof": fmt.lenient_eof(),
        "allow_missing_column_names": fmt.allow_missing_column_names(),
        "duplicate_header_mode": dup_header_mode_str,
        "max_rows": fmt.max_rows(),
        "is_quote_character_set": fmt.is_quote_character_set(),
        "is_escape_character_set": fmt.is_escape_character_set(),
        "is_comment_marker_set": fmt.is_comment_marker_set(),
        "is_null_string_set": fmt.is_null_string_set(),
        "error": Value::Null
    })
}

/// Handle parse op.
fn handle_parse(format: CsvFormat, input_csv: &str) -> Value {
    // Determine if a header row will be consumed from the input during parsing.
    // This happens when:
    //   (a) format.header() is Some([]) — auto-detect from first row, OR
    //   (b) format.header() is Some([nonempty]) AND skip_header_record is true.
    // In both cases, the parser's internal record_number counter is incremented
    // for the header row, but Java resets the counter afterwards (so data records
    // start at 1). We apply the same correction here.
    let header_consumed = match format.header() {
        Some(h) if h.is_empty() => true,        // auto-detect
        Some(_) if format.skip_header_record() => true, // explicit header + skip
        _ => false,
    };

    let mut parser = match CsvParser::<std::io::Cursor<Vec<u8>>>::parse_str(input_csv, format) {
        Ok(p) => p,
        Err(e) => {
            return json!({
                "records": [],
                "header_names": Value::Null,
                "header_comment": Value::Null,
                "trailer_comment": Value::Null,
                "error": translate_build_error(&e.to_string())
            });
        }
    };

    let header_names: Value = if let Some(names) = parser.header_names() {
        json!(names)
    } else {
        Value::Null
    };

    let mut records_json: Vec<Value> = Vec::with_capacity(64);
    let mut parse_error: Option<String> = None;

    loop {
        match parser.next_record() {
            Ok(Some(rec)) => {
                let values: Vec<Value> = rec.values().iter()
                    .map(|v| match v {
                        None => Value::Null,
                        Some(s) => json!(s),
                    })
                    .collect();
                let comment_val = rec.comment().map(|s| json!(s)).unwrap_or(Value::Null);
                records_json.push(json!({
                    "values": values,
                    "comment": comment_val,
                    "record_number": rec.record_number()
                }));
            }
            Ok(None) => break,
            Err(e) => {
                parse_error = Some(translate_build_error(&e.to_string()));
                break;
            }
        }
    }

    // Correct record_number offset: when a header row was consumed from the input,
    // the Rust parser's record_number starts at 2 for the first data record (the
    // header row used record_number=1 internally). Java resets the counter after
    // createHeaders(), so the first data record gets record_number=1. We match
    // Java's behavior by subtracting the offset.
    if header_consumed && !records_json.is_empty() {
        if let Some(first_rn) = records_json[0]["record_number"].as_i64() {
            let offset = first_rn - 1;
            if offset > 0 {
                for rec in &mut records_json {
                    if let Some(rn) = rec["record_number"].as_i64() {
                        rec["record_number"] = json!(rn - offset);
                    }
                }
            }
        }
    }

    let header_comment = parser.header_comment().map(|s| json!(s)).unwrap_or(Value::Null);
    let trailer_comment = parser.trailer_comment().map(|s| json!(s)).unwrap_or(Value::Null);

    json!({
        "records": records_json,
        "header_names": header_names,
        "header_comment": header_comment,
        "trailer_comment": trailer_comment,
        "error": parse_error.map(|e| json!(e)).unwrap_or(Value::Null)
    })
}

/// Returns true if the JSON value is a typed number object
/// `{"__type":"integer"|"long"|"double"|"number","value":N}`.
fn is_typed_number(v: &Value) -> bool {
    if let Value::Object(obj) = v {
        if let Some(t) = obj.get("__type").and_then(|t| t.as_str()) {
            matches!(t, "integer" | "long" | "double" | "number")
        } else {
            false
        }
    } else {
        false
    }
}

/// Decode a print value: string, null, or typed number object.
/// Returns (value_str, is_number).
fn decode_print_value_typed(v: &Value) -> (Option<String>, bool) {
    match v {
        Value::Null => (None, false),
        Value::String(s) => (Some(s.clone()), false),
        Value::Object(obj) if obj.contains_key("__type") => {
            let val_str = obj.get("value").map(|n| n.to_string());
            (val_str, true)
        }
        Value::Object(obj) => {
            if let Some(n) = obj.get("value") {
                (Some(n.to_string()), false)
            } else {
                (None, false)
            }
        }
        _ => (Some(v.to_string()), false),
    }
}

/// Handle print op.
fn handle_print(format: CsvFormat, req: &Value) -> Value {
    let mut buf: Vec<u8> = Vec::new();
    let mut printer = match CsvPrinter::new(&mut buf, format) {
        Ok(p) => p,
        Err(e) => {
            return json!({ "output": Value::Null, "record_count": 0i64, "error": translate_build_error(&e.to_string()) });
        }
    };

    // Handle header_comments from the REQUEST (not from format; format-level header_comments
    // are emitted by CsvPrinter::new() automatically)
    if let Some(hc) = req.get("header_comments").and_then(|v| v.as_array()) {
        for comment in hc {
            if let Some(c) = comment.as_str() {
                if let Err(e) = printer.print_comment(c) {
                    return json!({ "output": Value::Null, "record_count": 0i64, "error": translate_build_error(&e.to_string()) });
                }
            }
        }
    }

    // Helper: collect field values for one row and print as a record.
    // Uses printer.print_record_typed() to forward is_number for NON_NUMERIC awareness.
    fn print_row_values(printer: &mut CsvPrinter<&mut Vec<u8>>, fields: &[Value]) -> Result<(), String> {
        let pairs: Vec<(Option<String>, bool)> = fields.iter()
            .map(|f| decode_print_value_typed(f))
            .collect();
        printer.print_record_typed(pairs.iter().map(|(v, n)| (v.as_deref(), *n)))
            .map_err(|e| e.to_string())
    }

    // "records" key takes priority, then "input" as fallback (for fixture families
    // that pass the "op":"print" request with "input" instead of "records").
    let records_val = req.get("records").or_else(|| req.get("input"));

    let print_result: Result<(), String> = if let Some(records) = records_val {
        if let Some(rows) = records.as_array() {
            let mut err = None;
            for row in rows {
                if let Some(fields) = row.as_array() {
                    if let Err(e) = print_row_values(&mut printer, fields) {
                        err = Some(e);
                        break;
                    }
                }
            }
            if let Some(e) = err { Err(e) } else { Ok(()) }
        } else {
            Ok(())
        }
    } else if let Some(sequence) = req.get("sequence") {
        // Sequence: print each value as a field in the current record, NO final println.
        // This simulates calling printer.print() for each value without ending the record.
        if let Some(fields) = sequence.as_array() {
            let mut err = None;
            for f in fields {
                let (val, is_num) = decode_print_value_typed(f);
                if let Err(e) = printer.print_typed(val.as_deref(), is_num) {
                    err = Some(e.to_string());
                    break;
                }
            }
            if let Some(e) = err { Err(e) } else { Ok(()) }
        } else {
            Ok(())
        }
    } else if let Some(ops) = req.get("ops") {
        if let Some(ops_arr) = ops.as_array() {
            let mut err = None;
            for op in ops_arr {
                let op_name = op.get("op").and_then(|v| v.as_str()).unwrap_or("");
                match op_name {
                    "printRecord" => {
                        if let Some(vals) = op.get("values").and_then(|v| v.as_array()) {
                            if let Err(e) = print_row_values(&mut printer, vals) {
                                err = Some(e);
                                break;
                            }
                        }
                    }
                    "printRecords" => {
                        if let Some(rows) = op.get("values").and_then(|v| v.as_array()) {
                            for row in rows {
                                if let Some(fields) = row.as_array() {
                                    if let Err(e) = print_row_values(&mut printer, fields) {
                                        err = Some(e);
                                        break;
                                    }
                                }
                                if err.is_some() { break; }
                            }
                        }
                        if err.is_some() { break; }
                    }
                    "print" => {
                        // Single value; the key may be "value" or "values"
                        let f = op.get("value")
                            .or_else(|| op.get("values"))
                            .unwrap_or(&Value::Null);
                        let (val, is_num) = decode_print_value_typed(f);
                        if let Err(e) = printer.print_typed(val.as_deref(), is_num) {
                            err = Some(e.to_string());
                            break;
                        }
                    }
                    "printComment" => {
                        // The comment text may be in "comment" or "value"
                        let comment = op.get("value")
                            .or_else(|| op.get("comment"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if let Err(e) = printer.print_comment(comment) {
                            err = Some(e.to_string());
                            break;
                        }
                    }
                    "println" => {
                        if let Err(e) = printer.println() {
                            err = Some(e.to_string());
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(e) = err { Err(e) } else { Ok(()) }
        } else {
            Ok(())
        }
    } else {
        Ok(())
    };

    let record_count = printer.record_count();

    if let Err(e) = printer.flush() {
        return json!({ "output": Value::Null, "record_count": record_count, "error": translate_build_error(&e.to_string()) });
    }

    let output = String::from_utf8_lossy(&buf).into_owned();
    match print_result {
        Err(e) => json!({ "output": output, "record_count": record_count, "error": e }),
        Ok(()) => json!({ "output": output, "record_count": record_count, "error": Value::Null }),
    }
}

/// Handle record_ops op.
fn handle_record_ops(format: CsvFormat, input_csv: &str, queries: Value) -> Value {
    let ignore_header_case = format.ignore_header_case();

    let mut parser = match CsvParser::<std::io::Cursor<Vec<u8>>>::parse_str(input_csv, format) {
        Ok(p) => p,
        Err(e) => {
            return json!({ "results": [], "error": translate_build_error(&e.to_string()) });
        }
    };

    // Collect all records
    let mut all_values: Vec<Vec<Option<String>>> = Vec::new();
    let mut parse_error: Option<String> = None;
    loop {
        match parser.next_record() {
            Ok(Some(rec)) => {
                all_values.push(rec.values().iter().map(|v| v.as_ref().map(|s| s.to_string())).collect());
            }
            Ok(None) => break,
            Err(e) => { parse_error = Some(translate_build_error(&e.to_string())); break; }
        }
    }

    if let Some(e) = parse_error {
        return json!({ "results": [], "error": e });
    }

    // Get header map from parser (public API)
    let header_map: Option<HashMap<String, usize>> = parser.header_map().cloned();

    let queries_arr = match queries.as_array() {
        Some(a) => a,
        None => return json!({ "results": [], "error": Value::Null }),
    };

    let mut results: Vec<Value> = Vec::with_capacity(queries_arr.len());

    for query in queries_arr {
        let query_type = query.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let record_index = query.get("record_index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let rec_values = all_values.get(record_index);

        // Helper: get value at index (returns error if out of bounds)
        let get_at_index = |vals: &Vec<Option<String>>, idx_raw: i64| -> Value {
            if idx_raw < 0 || idx_raw as usize >= vals.len() {
                json!({ "value": Value::Null, "error": "ArrayIndexOutOfBoundsException" })
            } else {
                let val = vals[idx_raw as usize].as_deref().map(|s| json!(s)).unwrap_or(Value::Null);
                json!({ "value": val, "error": Value::Null })
            }
        };

        // Helper: lookup header index, with optional case-insensitive matching
        let lookup_name_idx = |name: &str| -> Option<usize> {
            let map = header_map.as_ref()?;
            if ignore_header_case {
                let lower = name.to_lowercase();
                map.get(&lower).copied()
            } else {
                map.get(name).copied()
            }
        };

        let result = match query_type {
            // get by integer index (using "arg" field)
            "get_index" | "get" => {
                let idx_raw = query.get("arg").and_then(|v| v.as_i64())
                    .or_else(|| query.get("index").and_then(|v| v.as_i64()))
                    .unwrap_or(0);
                match rec_values {
                    None => json!({ "value": Value::Null, "error": "record not found" }),
                    Some(vals) => get_at_index(vals, idx_raw),
                }
            }
            // get by name (using "arg" field)
            "get_name" | "get_by_name" => {
                let name = query.get("arg").and_then(|v| v.as_str())
                    .or_else(|| query.get("name").and_then(|v| v.as_str()))
                    .unwrap_or("");
                match rec_values {
                    None => json!({ "value": Value::Null, "error": "record not found" }),
                    Some(vals) => {
                        if header_map.is_none() {
                            // Java: No header mapping was specified → IllegalStateException
                            json!({ "value": Value::Null, "error": "IllegalStateException" })
                        } else {
                            match lookup_name_idx(name) {
                                Some(idx) if idx < vals.len() => {
                                    let val = vals[idx].as_deref().map(|s| json!(s)).unwrap_or(Value::Null);
                                    json!({ "value": val, "error": Value::Null })
                                }
                                Some(_) => {
                                    // Column exists in header map but record is short → IllegalArgumentException
                                    json!({ "value": Value::Null, "error": "IllegalArgumentException" })
                                }
                                None => {
                                    // Java: column name not found → IllegalArgumentException
                                    json!({ "value": Value::Null, "error": "IllegalArgumentException" })
                                }
                            }
                        }
                    }
                }
            }
            "size" => {
                match rec_values {
                    None => json!({ "value": Value::Null, "error": "record not found" }),
                    Some(vals) => json!({ "value": vals.len(), "error": Value::Null }),
                }
            }
            // is_set by index: true if index is within bounds
            "is_set_index" | "is_set" => {
                let idx_raw = query.get("arg").and_then(|v| v.as_i64())
                    .or_else(|| query.get("index").and_then(|v| v.as_i64()))
                    .unwrap_or(0);
                match rec_values {
                    None => json!({ "value": false, "error": Value::Null }),
                    Some(vals) => {
                        let is_set = idx_raw >= 0 && (idx_raw as usize) < vals.len();
                        json!({ "value": is_set, "error": Value::Null })
                    }
                }
            }
            // is_set by name: true if header exists AND index is within bounds
            "is_set_name" => {
                let name = query.get("arg").and_then(|v| v.as_str()).unwrap_or("");
                let is_set = match (rec_values, lookup_name_idx(name)) {
                    (Some(vals), Some(idx)) => idx < vals.len(),
                    _ => false,
                };
                json!({ "value": is_set, "error": Value::Null })
            }
            "is_mapped" => {
                let name = query.get("arg").and_then(|v| v.as_str())
                    .or_else(|| query.get("name").and_then(|v| v.as_str()))
                    .unwrap_or("");
                let mapped = lookup_name_idx(name).is_some();
                json!({ "value": mapped, "error": Value::Null })
            }
            "is_consistent" => {
                match rec_values {
                    None => json!({ "value": false, "error": Value::Null }),
                    Some(vals) => {
                        let consistent = match &header_map {
                            None => true,
                            Some(m) => m.len() == vals.len(),
                        };
                        json!({ "value": consistent, "error": Value::Null })
                    }
                }
            }
            "to_map" => {
                match rec_values {
                    None => json!({ "value": Value::Null, "error": "record not found" }),
                    Some(vals) => {
                        let mut map = serde_json::Map::new();
                        if let Some(hmap) = &header_map {
                            for (name, &idx) in hmap {
                                if idx < vals.len() {
                                    let val = vals[idx].as_deref().map(|s| json!(s)).unwrap_or(Value::Null);
                                    map.insert(name.clone(), val);
                                }
                            }
                        }
                        json!({ "value": map, "error": Value::Null })
                    }
                }
            }
            "to_list" => {
                match rec_values {
                    None => json!({ "value": Value::Null, "error": "record not found" }),
                    Some(vals) => {
                        let list: Vec<Value> = vals.iter()
                            .map(|v| v.as_deref().map(|s| json!(s)).unwrap_or(Value::Null))
                            .collect();
                        json!({ "value": list, "error": Value::Null })
                    }
                }
            }
            _ => json!({ "value": Value::Null, "error": format!("unknown query type: {}", query_type) }),
        };

        results.push(result);
    }

    json!({ "results": results, "error": Value::Null })
}

#[cfg(test)]
mod tests {
    use super::*;
    use commons_csv::format::CsvFormatBuilder;

    /// With auto-detected header (JSON "header": null),
    /// the first data record's record_number should be 1 (Java semantics: counter reset
    /// after createHeaders).
    #[test]
    fn test_parse_auto_header_record_number() {
        let fmt = CsvFormatBuilder::new_default()
            .set_header_vec(vec![])  // empty => auto-detect from first line
            .build()
            .unwrap();
        let csv = "name,value\nalice,1\nbob,2\n";
        let result = handle_parse(fmt, csv);
        let records = result["records"].as_array().unwrap();
        assert_eq!(records.len(), 2, "should have 2 data records (header consumed)");
        assert_eq!(result["header_names"], json!(["name", "value"]));
        assert_eq!(records[0]["record_number"], json!(1i64),
            "first data record after auto-detected header should be record_number=1");
        assert_eq!(records[1]["record_number"], json!(2i64));
    }

    /// With skip_header_record=true and explicit headers, the first data record's
    /// record_number should be 1 (Java semantics: counter reset after createHeaders).
    #[test]
    fn test_parse_skip_header_record_number() {
        let fmt = CsvFormatBuilder::new_default()
            .set_header_vec(vec!["Name".to_string(), "Value".to_string()])
            .set_skip_header_record(true)
            .build()
            .unwrap();
        let csv = "name,value\nalice,1\nbob,2\n";
        let result = handle_parse(fmt, csv);
        let records = result["records"].as_array().unwrap();
        assert_eq!(records.len(), 2, "should have 2 data records (header row skipped)");
        assert_eq!(result["header_names"], json!(["Name", "Value"]));
        assert_eq!(records[0]["record_number"], json!(1i64),
            "first data record after skip_header_record should be record_number=1");
        assert_eq!(records[1]["record_number"], json!(2i64));
    }

    /// header: null in JSON protocol = auto-detect from first row.
    #[test]
    fn test_build_format_header_null_means_auto_detect() {
        let fmt_val = serde_json::json!({"preset": "DEFAULT", "header": null});
        let fmt = build_format(&fmt_val).unwrap();
        assert_eq!(fmt.header(), Some(&[][..]));
    }

    /// When no preset is given and format is {}, use DEFAULT as base.
    #[test]
    fn test_build_format_empty_uses_default() {
        let fmt_val = serde_json::json!({});
        let fmt = build_format(&fmt_val).unwrap();
        assert_eq!(fmt.delimiter(), ',');
        assert_eq!(fmt.quote_character(), Some('"'));
    }

    /// A parse with a commented record populates the record's "comment" field (protocol op 1).
    #[test]
    fn test_parse_commented_record_has_comment_field() {
        let fmt = CsvFormatBuilder::new_default()
            .set_comment_marker(Some('#'))
            .build()
            .unwrap();
        let csv = "# this is a comment\nalice,1\n";
        let result = handle_parse(fmt, csv);
        let records = result["records"].as_array().unwrap();
        // The comment line should appear as a record with comment populated
        let comment_record = records.iter().find(|r| !r["comment"].is_null());
        assert!(comment_record.is_some(), "expected at least one record with comment populated");
        assert_eq!(comment_record.unwrap()["comment"], json!("this is a comment"));
    }

    /// NON_NUMERIC: typed-integer field printed unquoted; adjacent string field quoted.
    /// e.g. [{"__type":"integer","value":42},"abc"] -> 42,"abc"\r\n
    #[test]
    fn test_print_non_numeric_typed_integer_unquoted() {
        use serde_json::json;
        let req = json!({
            "format": {"preset": "DEFAULT", "quote_mode": "NON_NUMERIC"},
            "op": "print",
            "records": [[{"__type": "integer", "value": 42}, "abc"]]
        });
        let resp = handle_request(req);
        // 42 unquoted, "abc" quoted
        assert_eq!(resp["output"].as_str().unwrap(), "42,\"abc\"\r\n");
    }
}
