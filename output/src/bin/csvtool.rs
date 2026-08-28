// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! csvtool — JSON test driver for the commons_csv crate.
//!
//! Reads one JSON request from stdin, dispatches on `mode`, writes one JSON response to stdout.

#[cfg(feature = "csvtool-bin")]
use commons_csv::{CSVFormat, QuoteMode};

#[cfg(feature = "csvtool-bin")]
use serde_json::{json, Value};

#[cfg(feature = "csvtool-bin")]
use std::io::Write;

/// Map protocol format names (uppercase) to library names.
#[cfg(feature = "csvtool-bin")]
fn normalize_format_name(name: &str) -> &'static str {
    match name {
        "DEFAULT" => "Default",
        "EXCEL" => "Excel",
        "RFC4180" => "RFC4180",
        "MYSQL" => "MySQL",
        "TDF" => "TDF",
        "INFORMIX_UNLOAD" => "InformixUnload",
        "INFORMIX_UNLOAD_CSV" => "InformixUnloadCsv",
        "POSTGRESQL_CSV" => "PostgreSQLCsv",
        "POSTGRESQL_TEXT" => "PostgreSQLText",
        _ => "Default",
    }
}

#[cfg(feature = "csvtool-bin")]
fn build_format(opts: &Value) -> Result<CSVFormat, String> {
    let mut fmt = if let Some(p) = opts.get("predefined").and_then(|v| v.as_str()) {
        let lib_name = normalize_format_name(p);
        CSVFormat::value_of(lib_name).map_err(|e| e.to_string())?
    } else {
        CSVFormat::default()
    };

    if let Some(v) = opts.get("delimiter") {
        if let Some(s) = v.as_str() {
            let ch = s.chars().next().ok_or("delimiter must be a non-empty string")?;
            fmt = fmt.with_delimiter(ch);
        }
    }

    if let Some(v) = opts.get("quote") {
        if v.is_null() {
            fmt = fmt.with_quote(None);
        } else if let Some(s) = v.as_str() {
            let ch = s.chars().next().ok_or("quote must be a non-empty string or null")?;
            fmt = fmt.with_quote_char(ch);
        }
    }

    if let Some(v) = opts.get("quoteMode") {
        if !v.is_null() {
            if let Some(s) = v.as_str() {
                let qm = match s {
                    "ALL" => QuoteMode::ALL,
                    "ALL_NON_NULL" => QuoteMode::ALL_NON_NULL,
                    "MINIMAL" => QuoteMode::MINIMAL,
                    "NON_NUMERIC" => QuoteMode::NON_NUMERIC,
                    "NONE" => QuoteMode::NONE,
                    _ => return Err(format!("Unknown quoteMode: {}", s)),
                };
                fmt = fmt.with_quote_mode(qm);
            }
        }
    }

    if let Some(v) = opts.get("commentMarker") {
        if v.is_null() {
            fmt = fmt.with_comment_marker_opt(None);
        } else if let Some(s) = v.as_str() {
            let ch = s.chars().next().ok_or("commentMarker must be a non-empty string or null")?;
            fmt = fmt.with_comment_marker(ch);
        }
    }

    if let Some(v) = opts.get("escape") {
        if v.is_null() {
            fmt = fmt.with_escape(None);
        } else if let Some(s) = v.as_str() {
            let ch = s.chars().next().ok_or("escape must be a non-empty string or null")?;
            fmt = fmt.with_escape_char(ch);
        }
    }

    if let Some(v) = opts.get("ignoreSurroundingSpaces") {
        if let Some(b) = v.as_bool() { fmt = fmt.with_ignore_surrounding_spaces(b); }
    }
    if let Some(v) = opts.get("ignoreEmptyLines") {
        if let Some(b) = v.as_bool() { fmt = fmt.with_ignore_empty_lines(b); }
    }
    if let Some(v) = opts.get("skipHeaderRecord") {
        if let Some(b) = v.as_bool() { fmt = fmt.with_skip_header_record(b); }
    }
    if let Some(v) = opts.get("allowMissingColumnNames") {
        if let Some(b) = v.as_bool() { fmt = fmt.with_allow_missing_column_names(b); }
    }
    if let Some(v) = opts.get("ignoreHeaderCase") {
        if let Some(b) = v.as_bool() { fmt = fmt.with_ignore_header_case(b); }
    }
    if let Some(v) = opts.get("trim") {
        if let Some(b) = v.as_bool() { fmt = fmt.with_trim(b); }
    }
    if let Some(v) = opts.get("trailingDelimiter") {
        if let Some(b) = v.as_bool() { fmt = fmt.with_trailing_delimiter(b); }
    }
    if let Some(v) = opts.get("autoFlush") {
        if let Some(b) = v.as_bool() { fmt = fmt.with_auto_flush(b); }
    }
    if let Some(v) = opts.get("mutableRecords") {
        if let Some(b) = v.as_bool() { fmt = fmt.with_mutable_records(b); }
    }

    if let Some(v) = opts.get("recordSeparator") {
        if !v.is_null() {
            if let Some(s) = v.as_str() {
                fmt = fmt.with_record_separator_str(s);
            }
        }
    }
    if let Some(v) = opts.get("nullString") {
        if !v.is_null() {
            if let Some(s) = v.as_str() {
                fmt = fmt.with_null_string(s);
            }
        }
    }

    if let Some(v) = opts.get("header") {
        if !v.is_null() {
            if let Some(arr) = v.as_array() {
                if arr.is_empty() {
                    fmt = fmt.with_first_record_as_header();
                } else {
                    let headers: Vec<String> = arr.iter().map(|x| {
                        if x.is_null() { String::new() } else { x.as_str().unwrap_or("").to_string() }
                    }).collect();
                    fmt = fmt.with_header(headers);
                }
            }
        }
    }

    if let Some(v) = opts.get("headerComments") {
        if !v.is_null() {
            if let Some(arr) = v.as_array() {
                let comments: Vec<String> = arr.iter().map(|x| {
                    x.as_str().unwrap_or("").to_string()
                }).collect();
                fmt = fmt.with_header_comments(comments);
            }
        }
    }

    Ok(fmt)
}

#[cfg(feature = "csvtool-bin")]
fn format_to_json(fmt: &CSVFormat) -> Value {
    let qm = fmt.get_quote_mode().map(|m| match m {
        QuoteMode::ALL => "ALL",
        QuoteMode::ALL_NON_NULL => "ALL_NON_NULL",
        QuoteMode::MINIMAL => "MINIMAL",
        QuoteMode::NON_NUMERIC => "NON_NUMERIC",
        QuoteMode::NONE => "NONE",
    });
    json!({
        "delimiter": fmt.get_delimiter().to_string(),
        "quote": fmt.get_quote_character().map(|c| c.to_string()),
        "quoteMode": qm,
        "commentMarker": fmt.get_comment_marker().map(|c| c.to_string()),
        "escape": fmt.get_escape_character().map(|c| c.to_string()),
        "ignoreSurroundingSpaces": fmt.get_ignore_surrounding_spaces(),
        "ignoreEmptyLines": fmt.get_ignore_empty_lines(),
        "recordSeparator": fmt.get_record_separator(),
        "nullString": fmt.get_null_string(),
        "skipHeaderRecord": fmt.get_skip_header_record(),
        "allowMissingColumnNames": fmt.get_allow_missing_column_names(),
        "ignoreHeaderCase": fmt.get_ignore_header_case(),
        "trim": fmt.get_trim(),
        "trailingDelimiter": fmt.get_trailing_delimiter(),
        "autoFlush": fmt.get_auto_flush(),
        "mutableRecords": fmt.is_mutable_records(),
        "header": fmt.get_header().map(|h| h.iter().map(|s| Value::String(s.clone())).collect::<Vec<_>>()),
        "headerComments": fmt.get_header_comments().map(|h| h.iter().map(|s| Value::String(s.clone())).collect::<Vec<_>>()),
    })
}

#[cfg(feature = "csvtool-bin")]
fn handle_parse(req: &Value) -> Value {
    let fmt_opts = req.get("format").cloned().unwrap_or(json!({}));
    let fmt = match build_format(&fmt_opts) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };
    let input = match req.get("input").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return json!({"error": "missing input"}),
    };

    let mut parser = match commons_csv::parser::parse_str(&input, fmt) {
        Ok(p) => p,
        Err(e) => return json!({"error": e.to_string()}),
    };

    let records = match parser.records() {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}),
    };

    let header_map_val: Value = match parser.header_map() {
        Some(m) => {
            let mut obj = serde_json::Map::new();
            for (k, v) in m {
                obj.insert(k, json!(v));
            }
            Value::Object(obj)
        }
        None => Value::Null,
    };

    let first_eol = parser.first_end_of_line().map(|s| Value::String(s.to_string())).unwrap_or(Value::Null);
    let current_line = parser.current_line_number();
    let has_header_map = header_map_val.is_object();

    let recs: Vec<Value> = records.iter().map(|r| {
        let values: Vec<Value> = r.values().iter().map(|v| {
            match v {
                Some(s) => Value::String(s.clone()),
                None => Value::Null,
            }
        }).collect();

        let comment_val = r.comment().map(|c| Value::String(c.to_string())).unwrap_or(Value::Null);

        let mut obj = serde_json::Map::new();
        obj.insert("values".to_string(), Value::Array(values));
        obj.insert("comment".to_string(), comment_val);
        obj.insert("recordNumber".to_string(), json!(r.record_number()));
        obj.insert("characterPosition".to_string(), json!(r.character_position()));

        if has_header_map {
            let to_map = r.to_map();
            let mut map_obj = serde_json::Map::new();
            for (k, v) in to_map {
                map_obj.insert(k, Value::String(v));
            }
            obj.insert("map".to_string(), Value::Object(map_obj));
        }

        Value::Object(obj)
    }).collect();

    json!({
        "records": recs,
        "headerMap": header_map_val,
        "firstEndOfLine": first_eol,
        "currentLineNumber": current_line
    })
}

/// Write a comment line to `out`, replicating CSVPrinter::print_comment logic.
#[cfg(feature = "csvtool-bin")]
fn write_comment<W: Write>(fmt: &CSVFormat, comment: &str, out: &mut W, new_record: &mut bool) -> std::io::Result<()> {
    if !fmt.is_comment_marker_set() {
        return Ok(());
    }
    if !*new_record {
        fmt.println(out)?;
        *new_record = true;
    }
    let marker = fmt.get_comment_marker().unwrap();
    write!(out, "{} ", marker)?;
    let bytes = comment.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        match c {
            '\r' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    i += 1;
                }
                fmt.println(out)?;
                *new_record = true;
                write!(out, "{} ", marker)?;
                *new_record = false;
            }
            '\n' => {
                fmt.println(out)?;
                *new_record = true;
                write!(out, "{} ", marker)?;
                *new_record = false;
            }
            _ => {
                write!(out, "{}", c)?;
            }
        }
        i += 1;
    }
    fmt.println(out)?;
    *new_record = true;
    Ok(())
}

#[cfg(feature = "csvtool-bin")]
fn handle_print(req: &Value) -> Value {
    let fmt_opts = req.get("format").cloned().unwrap_or(json!({}));
    let fmt = match build_format(&fmt_opts) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };

    let rows = match req.get("rows").and_then(|v| v.as_array()) {
        Some(r) => r,
        None => return json!({"error": "missing rows"}),
    };

    let mut out: Vec<u8> = Vec::new();
    let mut new_record = true;

    // Emit header comments
    if let Some(comments) = fmt.get_header_comments().map(|c| c.to_vec()) {
        for comment in &comments {
            if let Err(e) = write_comment(&fmt, comment, &mut out, &mut new_record) {
                return json!({"error": e.to_string()});
            }
        }
    }

    // Emit header record (unless skip_header_record)
    if !fmt.get_skip_header_record() {
        if let Some(header) = fmt.get_header().map(|h| h.to_vec()) {
            let refs: Vec<&str> = header.iter().map(|s| s.as_str()).collect();
            if let Err(e) = fmt.print_record(&mut out, &refs) {
                return json!({"error": e.to_string()});
            }
            new_record = true;
        }
    }

    // Emit data rows
    for row in rows {
        let arr = match row.as_array() {
            Some(a) => a,
            None => return json!({"error": "row must be an array"}),
        };

        for elem in arr {
            if elem.is_null() {
                if let Err(e) = fmt.print_value_opt(None, &mut out, new_record) {
                    return json!({"error": e.to_string()});
                }
            } else if let Some(obj) = elem.as_object() {
                if let Some(num_str) = obj.get("num").and_then(|v| v.as_str()) {
                    // Number-typed value: in NON_NUMERIC mode, numbers are NOT quoted.
                    if fmt.get_quote_mode() == Some(QuoteMode::NON_NUMERIC) {
                        if !new_record {
                            if let Err(e) = write!(out, "{}", fmt.get_delimiter()) {
                                return json!({"error": e.to_string()});
                            }
                        }
                        if let Err(e) = out.write_all(num_str.as_bytes()) {
                            return json!({"error": e.to_string()});
                        }
                    } else {
                        if let Err(e) = fmt.print_value(num_str, &mut out, new_record) {
                            return json!({"error": e.to_string()});
                        }
                    }
                } else {
                    return json!({"error": "unknown object in row"});
                }
            } else if let Some(s) = elem.as_str() {
                if let Err(e) = fmt.print_value(s, &mut out, new_record) {
                    return json!({"error": e.to_string()});
                }
            } else {
                return json!({"error": "unsupported row element type"});
            }
            new_record = false;
        }

        if let Err(e) = fmt.println(&mut out) {
            return json!({"error": e.to_string()});
        }
        new_record = true;
    }

    let output = match String::from_utf8(out) {
        Ok(s) => s,
        Err(e) => return json!({"error": e.to_string()}),
    };
    json!({"output": output})
}

#[cfg(feature = "csvtool-bin")]
fn handle_format(req: &Value) -> Value {
    let name = match req.get("name").and_then(|v| v.as_str()) {
        Some(n) => n,
        None => return json!({"error": "missing name"}),
    };
    let lib_name = normalize_format_name(name);
    let fmt = match CSVFormat::value_of(lib_name) {
        Ok(f) => f,
        Err(e) => return json!({"error": e.to_string()}),
    };
    format_to_json(&fmt)
}

/// Strip the "Invalid format: " prefix from CsvError::InvalidFormat messages
/// to match Java exception messages.
#[cfg(feature = "csvtool-bin")]
fn strip_invalid_format_prefix(msg: &str) -> &str {
    msg.strip_prefix("Invalid format: ").unwrap_or(msg)
}

/// Extract a panic payload as a String.
#[cfg(feature = "csvtool-bin")]
fn panic_to_string(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        return s.to_string();
    }
    if let Some(s) = payload.downcast_ref::<String>() {
        return s.clone();
    }
    "unknown panic".to_string()
}

#[cfg(feature = "csvtool-bin")]
fn handle_validate(req: &Value) -> Value {
    let fmt_opts = req.get("format").cloned().unwrap_or(json!({}));

    // Suppress the default panic hook so no backtrace pollutes stderr.
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));

    // build_format may panic if delimiter/comment/escape is a line break.
    let fmt_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build_format(&fmt_opts)));

    std::panic::set_hook(prev_hook);

    let fmt = match fmt_result {
        Ok(Ok(f)) => f,
        Ok(Err(e)) => return json!({"error": strip_invalid_format_prefix(&e).to_string()}),
        Err(payload) => {
            let msg = panic_to_string(payload);
            return json!({"error": msg});
        }
    };

    match fmt.validate() {
        Ok(()) => json!({"ok": true}),
        Err(e) => {
            // CsvError::InvalidFormat stores the exact Java message; strip our prefix.
            let msg = e.to_string();
            json!({"error": strip_invalid_format_prefix(&msg).to_string()})
        }
    }
}

#[cfg(feature = "csvtool-bin")]
fn handle_record(req: &Value) -> Value {
    let fmt_opts = req.get("format").cloned().unwrap_or(json!({}));
    let fmt = match build_format(&fmt_opts) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };
    let input = match req.get("input").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return json!({"error": "missing input"}),
    };
    let ops = match req.get("ops").and_then(|v| v.as_array()) {
        Some(o) => o.clone(),
        None => return json!({"error": "missing ops"}),
    };

    let mut parser = match commons_csv::parser::parse_str(&input, fmt) {
        Ok(p) => p,
        Err(e) => return json!({"error": e.to_string()}),
    };

    let records = match parser.records() {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}),
    };

    let first_record = match records.into_iter().next() {
        Some(r) => r,
        None => return json!({"error": "no records"}),
    };

    let mut record = first_record;
    let mut results: Vec<Value> = Vec::with_capacity(ops.len());

    for op in &ops {
        let op_name = match op.get("op").and_then(|v| v.as_str()) {
            Some(s) => s,
            None => return json!({"error": "missing op"}),
        };

        let result = match op_name {
            "get" => {
                let name = op.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let val = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    record.get_by_name(name).map(|s| s.to_string())
                }));
                match val {
                    Ok(Some(s)) => Value::String(s),
                    Ok(None) => Value::Null,
                    Err(_) => return json!({"error": format!("no mapping for name: {}", name)}),
                }
            }
            "getIdx" => {
                let i = op.get("i").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                match record.get_opt(i) {
                    Some(Some(s)) => Value::String(s.to_string()),
                    Some(None) => Value::Null,
                    None => return json!({"error": format!("index {} out of range", i)}),
                }
            }
            "isMapped" => {
                let name = op.get("name").and_then(|v| v.as_str()).unwrap_or("");
                Value::Bool(record.is_mapped(name))
            }
            "isSet" => {
                let name = op.get("name").and_then(|v| v.as_str()).unwrap_or("");
                Value::Bool(record.is_set(name))
            }
            "isConsistent" => Value::Bool(record.is_consistent()),
            "size" => json!(record.size()),
            "isMutable" => Value::Bool(record.is_mutable()),
            "immutable" => {
                record = record.immutable();
                Value::Null
            }
            "withValue" => {
                let name = op.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let value = op.get("value").and_then(|v| v.as_str()).map(|s| s.to_string());
                record = record.with_value_by_name(name, value.clone());
                // Report the post-mutation value (re-read from the updated record)
                match record.get_by_name(name) {
                    Some(s) => Value::String(s.to_string()),
                    None => Value::Null,
                }
            }
            "mutableThenWithValue" => {
                let name = op.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let value = op.get("value").and_then(|v| v.as_str()).map(|s| s.to_string());
                record = record.mutable();
                record = record.with_value_by_name(name, value.clone());
                // Report the post-mutation value (re-read from the updated record)
                match record.get_by_name(name) {
                    Some(s) => Value::String(s.to_string()),
                    None => Value::Null,
                }
            }
            "toMap" => {
                let m = record.to_map();
                let mut obj = serde_json::Map::new();
                for (k, v) in m {
                    obj.insert(k, Value::String(v));
                }
                Value::Object(obj)
            }
            _ => return json!({"error": format!("unknown op: {}", op_name)}),
        };
        results.push(result);
    }

    json!({"results": results})
}

#[cfg(feature = "csvtool-bin")]
fn main() {
    use std::io::Read;
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).expect("read stdin");
    let req: Value = match serde_json::from_str(&input) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", json!({"error": format!("invalid JSON: {}", e)}));
            return;
        }
    };

    let mode = req.get("mode").and_then(|v| v.as_str()).unwrap_or("");
    let response = match mode {
        "parse" => handle_parse(&req),
        "print" => handle_print(&req),
        "format" => handle_format(&req),
        "validate" => handle_validate(&req),
        "record" => handle_record(&req),
        _ => json!({"error": format!("unknown mode: {}", mode)}),
    };

    println!("{}", response);
}

#[cfg(not(feature = "csvtool-bin"))]
fn main() {
    eprintln!("csvtool requires the csvtool-bin feature");
    std::process::exit(1);
}
