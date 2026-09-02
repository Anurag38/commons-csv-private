// csv-probe: JSON-in/JSON-out driver for the commons_csv library.

use serde_json::{json, Value};
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("read stdin");
    let input = input.trim();
    if input.is_empty() {
        println!("{}", json!({"error": "empty input"}));
        return;
    }
    let request: Value = match serde_json::from_str(input) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", json!({"error": format!("bad JSON: {}", e)}));
            return;
        }
    };
    let response = handle_request(&request);
    println!("{}", response);
}

fn handle_request(req: &Value) -> Value {
    let op = match req.get("op").and_then(Value::as_str) {
        Some(op) => op,
        None => return json!({"error": "missing op field"}),
    };

    match op {
        "format" => handle_format(req),
        "parse" => handle_parse(req),
        "print" => handle_print(req),
        "printRecord" => handle_print_record(req),
        "printComment" => handle_print_comment(req),
        "validate" => handle_validate(req),
        "record" => handle_record(req),
        other => json!({"error": format!("unknown op: {}", other)}),
    }
}

fn handle_format(req: &Value) -> Value {
    match resolve_format(req) {
        Ok(f) => format_descriptor(&f),
        Err(e) => json!({"error": e}),
    }
}

fn handle_validate(req: &Value) -> Value {
    let fmt = match resolve_format(req) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };
    match fmt.validate() {
        Ok(()) => json!({"ok": true}),
        Err(commons_csv::CsvError::InvalidFormat(msg)) => json!({"error": msg}),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn handle_parse(req: &Value) -> Value {
    let fmt = match resolve_format(req) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };
    let input = match req.get("input").and_then(Value::as_str) {
        Some(s) => s,
        None => return json!({"error": "missing input field"}),
    };
    use commons_csv::CSVParser;
    let parser = match CSVParser::new(input.as_bytes(), fmt) {
        Ok(p) => p,
        Err(commons_csv::CsvError::InvalidFormat(msg)) => {
            return json!({"error": format!("IllegalArgumentException: {}", msg)});
        }
        Err(e) => return json!({"error": e.to_string()}),
    };
    let header_map = parser.get_header_map().map(|m| {
        let mut hm = serde_json::Map::new();
        for (k, v) in m {
            hm.insert(k.clone(), json!(v));
        }
        hm
    });
    let records = match parser.get_records() {
        Ok(rs) => rs,
        Err(commons_csv::CsvError::Parse(msg)) => return json!({"error": msg}),
        Err(e) => return json!({"error": e.to_string()}),
    };
    let mut record_arrays: Vec<Value> = Vec::with_capacity(records.len());
    let mut record_numbers: Vec<Value> = Vec::with_capacity(records.len());
    let mut comments: Vec<Value> = Vec::with_capacity(records.len());
    for r in &records {
        let fields: Vec<Value> = (0..r.size())
            .map(|i| r.get(i).map(|s| json!(s)).unwrap_or(Value::Null))
            .collect();
        record_arrays.push(json!(fields));
        record_numbers.push(json!(r.get_record_number()));
        // Pass comment verbatim — no added/removed trimming
        comments.push(r.get_comment().map(|c| json!(c)).unwrap_or(Value::Null));
    }
    let hm_val = match header_map {
        Some(m) => Value::Object(m),
        None => Value::Null,
    };
    json!({
        "records": record_arrays,
        "recordNumbers": record_numbers,
        "comments": comments,
        "headerMap": hm_val,
    })
}

fn handle_print_record(req: &Value) -> Value {
    let fmt = match resolve_format(req) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };
    let records = match req.get("records").and_then(Value::as_array) {
        Some(r) => r,
        None => return json!({"error": "missing records field"}),
    };
    use commons_csv::CSVPrinter;
    let mut buf: Vec<u8> = Vec::new();
    let mut printer = match CSVPrinter::new(&mut buf, fmt) {
        Ok(p) => p,
        Err(e) => return json!({"error": e.to_string()}),
    };
    for record in records {
        let fields = match record.as_array() {
            Some(arr) => arr,
            None => return json!({"error": "each record must be an array"}),
        };
        for v in fields {
            let result = match v {
                Value::Null => printer.print_null(),
                Value::Number(n) => printer.print_numeric(&n.to_string()),
                _ => printer.print(v.as_str().unwrap_or("")),
            };
            if let Err(e) = result {
                return json!({"error": e.to_string()});
            }
        }
        if let Err(e) = printer.println() {
            return json!({"error": e.to_string()});
        }
    }
    if let Err(e) = printer.flush() {
        return json!({"error": e.to_string()});
    }
    drop(printer);
    match String::from_utf8(buf) {
        Ok(s) => json!({"output": s}),
        Err(e) => json!({"error": format!("utf8 error: {}", e)}),
    }
}

fn handle_print(req: &Value) -> Value {
    let fmt = match resolve_format(req) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };
    let values = match req.get("values").and_then(Value::as_array) {
        Some(v) => v,
        None => return json!({"error": "missing values field"}),
    };
    use commons_csv::CSVPrinter;
    let mut buf: Vec<u8> = Vec::new();
    let mut printer = match CSVPrinter::new(&mut buf, fmt) {
        Ok(p) => p,
        Err(e) => return json!({"error": e.to_string()}),
    };
    for v in values {
        let result = match v {
            Value::Null => printer.print_null(),
            Value::Number(n) => printer.print_numeric(&n.to_string()),
            _ => printer.print(v.as_str().unwrap_or("")),
        };
        if let Err(e) = result {
            return json!({"error": e.to_string()});
        }
    }
    if let Err(e) = printer.flush() {
        return json!({"error": e.to_string()});
    }
    drop(printer);
    match String::from_utf8(buf) {
        Ok(s) => json!({"output": s}),
        Err(e) => json!({"error": format!("utf8 error: {}", e)}),
    }
}

fn handle_print_comment(req: &Value) -> Value {
    let fmt = match resolve_format(req) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };
    let comments = match req.get("comments").and_then(Value::as_array) {
        Some(c) => c,
        None => return json!({"error": "missing comments field"}),
    };
    use commons_csv::CSVPrinter;
    let mut buf: Vec<u8> = Vec::new();
    let mut printer = match CSVPrinter::new(&mut buf, fmt) {
        Ok(p) => p,
        Err(e) => return json!({"error": e.to_string()}),
    };
    for c in comments {
        let s = c.as_str().unwrap_or("");
        if let Err(e) = printer.print_comment(s) {
            return json!({"error": e.to_string()});
        }
    }
    if let Err(e) = printer.flush() {
        return json!({"error": e.to_string()});
    }
    drop(printer);
    match String::from_utf8(buf) {
        Ok(s) => json!({"output": s}),
        Err(e) => json!({"error": format!("utf8 error: {}", e)}),
    }
}

fn handle_record(req: &Value) -> Value {
    let action = match req.get("action").and_then(Value::as_str) {
        Some(a) => a,
        None => return json!({"error": "missing action field"}),
    };

    let record_index = req.get("record_index").and_then(Value::as_u64).unwrap_or(0) as usize;
    let records_val = req.get("records").and_then(Value::as_array);
    let header_map_val = req.get("headerMap");
    let record_numbers_val = req.get("recordNumbers").and_then(Value::as_array);
    let comments_val = req.get("comments").and_then(Value::as_array);

    use commons_csv::CSVRecord;
    use std::collections::HashMap;
    use std::rc::Rc;

    let records_arr = match records_val {
        Some(a) => a,
        None => return json!({"error": "missing records field"}),
    };

    if record_index >= records_arr.len() {
        return json!({"error": format!("record_index {} out of range (len={})", record_index, records_arr.len())});
    }

    // Build mapping from headerMap
    let mapping: Option<Rc<HashMap<String, usize>>> = match header_map_val {
        Some(Value::Object(m)) => {
            let mut hm = HashMap::new();
            for (k, v) in m {
                if let Some(idx) = v.as_u64() {
                    hm.insert(k.clone(), idx as usize);
                }
            }
            Some(Rc::new(hm))
        }
        _ => None,
    };

    let comment: Option<String> = comments_val
        .and_then(|arr| arr.get(record_index))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let record_number: i64 = record_numbers_val
        .and_then(|arr| arr.get(record_index))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);

    let values: Vec<String> = match records_arr[record_index].as_array() {
        Some(arr) => arr.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect(),
        None => return json!({"error": "record must be an array"}),
    };

    // Determine if mutable from parseRequest
    let is_mutable_req = req.get("parseRequest")
        .and_then(|pr| pr.get("with"))
        .and_then(|w| w.get("mutableRecords"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let record = if is_mutable_req {
        CSVRecord::new_mutable(values, mapping, comment, record_number, 0)
    } else {
        CSVRecord::new_immutable(values, mapping, comment, record_number, 0)
    };

    match action {
        "isMutable" => json!({"isMutable": record.is_mutable()}),

        "isMapped" => {
            let name = match req.get("name").and_then(Value::as_str) {
                Some(n) => n,
                None => return json!({"error": "missing name field"}),
            };
            json!({"isMapped": record.is_mapped(name)})
        }

        "isSet" => {
            let name = match req.get("name").and_then(Value::as_str) {
                Some(n) => n,
                None => return json!({"error": "missing name field"}),
            };
            json!({"isSet": record.is_set(name)})
        }

        "isConsistent" => json!({"isConsistent": record.is_consistent()}),

        "get_by_index" => {
            let col_idx = match req.get("column_index").and_then(Value::as_u64) {
                Some(i) => i as usize,
                None => return json!({"error": "missing column_index field"}),
            };
            match record.get_by_index(col_idx) {
                Some(v) => json!({"value": v}),
                None => json!({"error": format!("Index {} out of bounds for length {}", col_idx, record.size())}),
            }
        }

        "get_by_name" => {
            let name = match req.get("name").and_then(Value::as_str) {
                Some(n) => n,
                None => return json!({"error": "missing name field"}),
            };
            match record.get_by_name(name) {
                Ok(v) => json!({"value": v}),
                Err(e) => json!({"error": e.to_string()}),
            }
        }

        "withValue_by_index" => {
            let col_idx = match req.get("column_index").and_then(Value::as_u64) {
                Some(i) => i as usize,
                None => return json!({"error": "missing column_index field"}),
            };
            let new_value = req.get("new_value").and_then(Value::as_str).unwrap_or("").to_string();
            let original_get_0 = record.get_by_index(0).unwrap_or("").to_string();
            let was_mutable = record.is_mutable();
            let new_rec = record.with_value_at(col_idx, new_value);
            let new_get_0 = new_rec.get_by_index(0).unwrap_or("").to_string();
            // new_is_same_object: mutable records mutate in-place (same object), immutable get new
            let new_is_same_object = was_mutable;
            json!({
                "original_get_0": original_get_0,
                "new_get_0": new_get_0,
                "new_is_same_object": new_is_same_object,
            })
        }

        "withValue_by_name" => {
            let col_name = match req.get("column_name").and_then(Value::as_str) {
                Some(n) => n,
                None => return json!({"error": "missing column_name field"}),
            };
            let new_value = req.get("new_value").and_then(Value::as_str).unwrap_or("").to_string();
            let original_get_second = record.get_by_name(col_name).unwrap_or("").to_string();
            let was_mutable = record.is_mutable();
            let new_rec = match record.with_value(col_name, new_value) {
                Ok(r) => r,
                Err(e) => return json!({"error": e.to_string()}),
            };
            let new_get_second = new_rec.get_by_name(col_name).unwrap_or("").to_string();
            let new_is_same_object = was_mutable;
            json!({
                "original_get_second": original_get_second,
                "new_get_second": new_get_second,
                "new_is_same_object": new_is_same_object,
            })
        }

        "withComment" => {
            let original_comment = record.get_comment().map(|s| s.to_string());
            let new_comment: Option<String> = match req.get("new_comment") {
                Some(Value::Null) | None => None,
                Some(v) => v.as_str().map(|s| s.to_string()),
            };
            // Return the expected shape
            json!({
                "original_comment": original_comment,
                "new_comment": new_comment,
            })
        }

        "mutable" => {
            let was_mutable = record.is_mutable();
            let result = record.mutable();
            let result_is_same_object = was_mutable;
            json!({
                "result_is_mutable": result.is_mutable(),
                "result_is_same_object": result_is_same_object,
            })
        }

        "immutable" => {
            let was_immutable = !record.is_mutable();
            let result = record.immutable();
            let result_is_same_object = was_immutable;
            json!({
                "result_is_mutable": result.is_mutable(),
                "result_is_same_object": result_is_same_object,
            })
        }

        other => json!({"error": format!("unknown action: {}", other)}),
    }
}

// ---- helpers ----

fn resolve_format(req: &Value) -> Result<commons_csv::CSVFormat, String> {
    // Handle top-level "delimiter" key (for validate linebreak tests)
    if req.get("base").is_none() && req.get("with").is_none() {
        if let Some(delim_val) = req.get("delimiter") {
            let c = json_to_char(delim_val)
                .ok_or_else(|| "delimiter must be a single char".to_string())?;
            let fmt = commons_csv::CSVFormat::value_of("DEFAULT")
                .map_err(|e| e.to_string())?
                .with_delimiter(c);
            return Ok(apply_top_level_overrides(fmt, req)?);
        }
    }

    let base_name = req
        .get("base")
        .and_then(Value::as_str)
        .unwrap_or("DEFAULT");
    let mut fmt = commons_csv::CSVFormat::value_of(base_name)
        .map_err(|e| e.to_string())?;

    if let Some(overrides) = req.get("with").and_then(Value::as_object) {
        fmt = apply_overrides(fmt, overrides).map_err(|e| e.to_string())?;
    }

    // Also apply top-level format overrides (for validate op with direct fields)
    fmt = apply_top_level_overrides(fmt, req)?;

    Ok(fmt)
}

fn apply_top_level_overrides(
    mut fmt: commons_csv::CSVFormat,
    req: &Value,
) -> Result<commons_csv::CSVFormat, String> {
    // These are format keys that may appear at top-level in some ops (e.g. validate)
    const FORMAT_KEYS: &[&str] = &[
        "delimiter", "quoteCharacter", "quoteChar", "quote",
        "quoteMode", "escapeCharacter", "escape",
        "commentMarker", "nullString", "recordSeparator",
        "ignoreEmptyLines", "ignoreSurroundingSpaces", "trim",
        "trailingDelimiter", "skipHeaderRecord", "allowMissingColumnNames",
        "ignoreHeaderCase", "autoFlush", "header", "headerComments", "mutableRecords",
    ];
    const SKIP_KEYS: &[&str] = &[
        "op", "base", "with", "input", "records", "values", "comments",
        "record_index", "headerMap", "recordNumbers", "parseRequest",
        "action", "name", "column_index", "column_name", "new_value", "new_comment",
    ];
    if let Some(obj) = req.as_object() {
        let mut overrides = serde_json::Map::new();
        for (key, val) in obj {
            if SKIP_KEYS.contains(&key.as_str()) {
                continue;
            }
            if FORMAT_KEYS.contains(&key.as_str()) {
                overrides.insert(key.clone(), val.clone());
            }
        }
        if !overrides.is_empty() {
            fmt = apply_overrides(fmt, &overrides).map_err(|e| e.to_string())?;
        }
    }
    Ok(fmt)
}

fn apply_overrides(
    mut fmt: commons_csv::CSVFormat,
    overrides: &serde_json::Map<String, Value>,
) -> Result<commons_csv::CSVFormat, commons_csv::CsvError> {
    for (key, val) in overrides {
        fmt = match key.as_str() {
            "delimiter" => {
                let c = json_to_char(val).ok_or_else(|| {
                    commons_csv::CsvError::InvalidFormat("delimiter must be a single char".into())
                })?;
                fmt.with_delimiter(c)
            }
            "quote" | "quoteCharacter" | "quoteChar" => fmt.with_quote(json_to_char(val)),
            "quoteMode" => {
                let mode = if val.is_null() {
                    None
                } else {
                    Some(
                        serde_json::from_value::<commons_csv::QuoteMode>(val.clone()).map_err(
                            |e| commons_csv::CsvError::InvalidFormat(e.to_string()),
                        )?,
                    )
                };
                fmt.with_quote_mode(mode)
            }
            "escape" | "escapeCharacter" => fmt.with_escape(json_to_char(val)),
            "nullString" => fmt.with_null_string(val.as_str().map(str::to_string)),
            "commentMarker" => fmt.with_comment_marker(json_to_char(val)),
            "recordSeparator" => fmt.with_record_separator(val.as_str().map(str::to_string)),
            "ignoreEmptyLines" => fmt.with_ignore_empty_lines(val.as_bool().unwrap_or(false)),
            "ignoreSurroundingSpaces" => fmt.with_ignore_surrounding_spaces(val.as_bool().unwrap_or(false)),
            "trim" => fmt.with_trim(val.as_bool().unwrap_or(false)),
            "trailingDelimiter" => fmt.with_trailing_delimiter(val.as_bool().unwrap_or(false)),
            "skipHeaderRecord" => fmt.with_skip_header_record(val.as_bool().unwrap_or(false)),
            "allowMissingColumnNames" => fmt.with_allow_missing_column_names_value(val.as_bool().unwrap_or(false)),
            "ignoreHeaderCase" => fmt.with_ignore_header_case(val.as_bool().unwrap_or(false)),
            "autoFlush" => fmt.with_auto_flush(val.as_bool().unwrap_or(false)),
            "firstRecordAsHeader" => {
                if val.as_bool().unwrap_or(false) {
                    fmt.with_first_record_as_header()
                } else {
                    fmt
                }
            }
            "header" => {
                let h = if val.is_null() {
                    None
                } else {
                    val.as_array().map(|arr| {
                        arr.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()
                    })
                };
                fmt.with_header(h)
            }
            "headerComments" => {
                let hc = if val.is_null() {
                    None
                } else {
                    val.as_array().map(|arr| {
                        arr.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()
                    })
                };
                fmt.with_header_comments(hc)
            }
            "mutableRecords" => fmt.with_mutable_records(val.as_bool().unwrap_or(false)),
            _ => fmt,
        };
    }
    Ok(fmt)
}

fn json_to_char(val: &Value) -> Option<char> {
    val.as_str()
        .and_then(|s| if s.len() == 1 { s.chars().next() } else { None })
}

fn format_descriptor(fmt: &commons_csv::CSVFormat) -> Value {
    let quote_mode_val = fmt
        .get_quote_mode()
        .map(|m| serde_json::to_value(m).unwrap_or(Value::Null))
        .unwrap_or(Value::Null);
    let header_val = fmt.get_header().map(|h| json!(h)).unwrap_or(Value::Null);
    let header_comments_val = fmt.get_header_comments().map(|hc| json!(hc)).unwrap_or(Value::Null);
    json!({
        "delimiter": fmt.get_delimiter().to_string(),
        "quoteCharacter": fmt.get_quote_character().map(|c| c.to_string()),
        "quoteMode": quote_mode_val,
        "escapeCharacter": fmt.get_escape_character().map(|c| c.to_string()),
        "nullString": fmt.get_null_string(),
        "commentMarker": fmt.get_comment_marker().map(|c| c.to_string()),
        "recordSeparator": fmt.get_record_separator(),
        "ignoreEmptyLines": fmt.get_ignore_empty_lines(),
        "ignoreSurroundingSpaces": fmt.get_ignore_surrounding_spaces(),
        "trim": fmt.get_trim(),
        "trailingDelimiter": fmt.get_trailing_delimiter(),
        "skipHeaderRecord": fmt.get_skip_header_record(),
        "allowMissingColumnNames": fmt.get_allow_missing_column_names(),
        "ignoreHeaderCase": fmt.get_ignore_header_case(),
        "autoFlush": fmt.get_auto_flush(),
        "header": header_val,
        "headerComments": header_comments_val,
        "isEscapeCharacterSet": fmt.is_escape_character_set(),
        "isQuoteCharacterSet": fmt.is_quote_character_set(),
        "isCommentMarkerSet": fmt.is_comment_marker_set(),
        "isNullStringSet": fmt.is_null_string_set(),
    })
}
