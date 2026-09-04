/// Differential-oracle probe CLI for commons_csv.
/// Reads one JSON request from stdin, writes one JSON response to stdout.
/// Uses serde_json for JSON parsing (available as crate dependency).

use commons_csv::{
    CSVFormat, CSVParser, CSVPrinter, CsvError, Predefined, QuoteMode, tokenize,
};
use serde_json::{json, Value};
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("read stdin");
    let response = handle_request(input.trim());
    println!("{}", response);
}

fn handle_request(json_str: &str) -> String {
    match process(json_str) {
        Ok(v) => v.to_string(),
        Err(e) => json!({"error": e.to_string()}).to_string(),
    }
}

fn process(json_str: &str) -> Result<Value, CsvError> {
    let req: Value = serde_json::from_str(json_str)
        .map_err(|e| CsvError::Io(format!("JSON parse error: {}", e)))?;

    let op = req["op"].as_str().unwrap_or("");
    let fmt_val = &req["format"];
    let format = build_format(fmt_val)?;

    match op {
        "parse" => {
            let input = req["input"].as_str().unwrap_or("");
            do_parse(input, format)
        }
        "tokenize" => {
            let input = req["input"].as_str().unwrap_or("");
            do_tokenize(input, format)
        }
        "print" => {
            let records = parse_records(&req["records"]);
            do_print(records, format)
        }
        "format" => {
            let records = parse_records(&req["records"]);
            do_format(records, format)
        }
        _ => Err(CsvError::Io(format!("unknown op: {}", op))),
    }
}

// ---- Operations ----

fn do_parse(input: &str, format: CSVFormat) -> Result<Value, CsvError> {
    let mut parser = CSVParser::new(input, format)?;
    let records = parser.get_records()?;
    let header_map = parser.get_header_map();
    let first_eol = parser.get_first_end_of_line();

    let records_json: Vec<Value> = records.iter().map(|rec| {
        let values: Vec<Value> = rec.values.iter().map(|v| match v {
            None => Value::Null,
            Some(s) => Value::String(s.clone()),
        }).collect();
        json!({
            "values": values,
            "comment": rec.comment,
            "record_number": rec.record_number,
            "character_position": rec.character_position,
        })
    }).collect();

    let header_map_json = match header_map {
        None => Value::Null,
        Some(m) => {
            let mut sorted: Vec<(String, usize)> = m.into_iter().collect();
            sorted.sort_by_key(|(_, v)| *v);
            let mut obj = serde_json::Map::new();
            for (k, v) in sorted {
                obj.insert(k, json!(v));
            }
            Value::Object(obj)
        }
    };

    Ok(json!({
        "records": records_json,
        "header_map": header_map_json,
        "first_eol": first_eol,
    }))
}

fn do_tokenize(input: &str, format: CSVFormat) -> Result<Value, CsvError> {
    let tokens = tokenize(input, format)?;
    let arr: Vec<Value> = tokens.iter().map(|tok| {
        json!({
            "type": tok.token_type,
            "content": tok.content,
            "is_ready": tok.is_ready,
        })
    }).collect();
    Ok(json!({"tokens": arr}))
}

fn do_print(records: Vec<Vec<Option<String>>>, format: CSVFormat) -> Result<Value, CsvError> {
    let mut printer = CSVPrinter::new(format)?;
    for record in &records {
        let vals: Vec<Option<&str>> = record.iter().map(|v| v.as_deref()).collect();
        printer.print_record(&vals)?;
    }
    Ok(json!({"output": printer.get_out()}))
}

fn do_format(records: Vec<Vec<Option<String>>>, format: CSVFormat) -> Result<Value, CsvError> {
    let record = records.into_iter().next().unwrap_or_default();
    let vals: Vec<Option<&str>> = record.iter().map(|v| v.as_deref()).collect();
    let output = format.format(&vals);
    Ok(json!({"output": output}))
}

// ---- Helpers ----

fn parse_records(val: &Value) -> Vec<Vec<Option<String>>> {
    match val.as_array() {
        None => vec![],
        Some(arr) => arr.iter().filter_map(|row| {
            row.as_array().map(|fields| {
                fields.iter().map(|f| {
                    if f.is_null() { None } else { f.as_str().map(|s| s.to_string()) }
                }).collect()
            })
        }).collect(),
    }
}

fn build_format(v: &Value) -> Result<CSVFormat, CsvError> {
    if v.is_null() || !v.is_object() {
        return Ok(CSVFormat::default_format());
    }

    // Start from predefined if specified
    let mut fmt = if let Some(name) = v["predefined"].as_str() {
        Predefined::from_name(name)
            .ok_or_else(|| CsvError::IllegalArgument(format!("unknown predefined: {}", name)))?
            .get_format()
    } else {
        CSVFormat::default_format()
    };

    // Apply overrides
    if let Some(d) = v["delimiter"].as_str() {
        if let Some(c) = d.chars().next() {
            fmt = fmt.with_delimiter(c)?;
        }
    }

    if let Some(q) = v.get("quote") {
        if q.is_null() {
            fmt = fmt.with_quote_char(None)?;
        } else if let Some(s) = q.as_str() {
            fmt = fmt.with_quote_char(s.chars().next())?;
        }
    }

    if let Some(qm_val) = v.get("quote_mode") {
        if qm_val.is_null() {
            fmt = fmt.with_quote_mode(None)?;
        } else if let Some(s) = qm_val.as_str() {
            let qm = match s {
                "ALL" => QuoteMode::ALL,
                "ALL_NON_NULL" => QuoteMode::ALL_NON_NULL,
                "MINIMAL" => QuoteMode::MINIMAL,
                "NON_NUMERIC" => QuoteMode::NON_NUMERIC,
                "NONE" => QuoteMode::NONE,
                _ => return Err(CsvError::IllegalArgument(format!("unknown quote_mode: {}", s))),
            };
            fmt = fmt.with_quote_mode(Some(qm))?;
        }
    }

    if let Some(c) = v.get("comment") {
        if c.is_null() {
            fmt = fmt.with_comment_marker(None)?;
        } else if let Some(s) = c.as_str() {
            fmt = fmt.with_comment_marker(s.chars().next())?;
        }
    }

    if let Some(e) = v.get("escape") {
        if e.is_null() {
            fmt = fmt.with_escape_char(None)?;
        } else if let Some(s) = e.as_str() {
            fmt = fmt.with_escape_char(s.chars().next())?;
        }
    }

    if let Some(b) = v["ignore_surrounding_spaces"].as_bool() {
        fmt = fmt.with_ignore_surrounding_spaces(b)?;
    }
    if let Some(b) = v["ignore_empty_lines"].as_bool() {
        fmt = fmt.with_ignore_empty_lines(b)?;
    }

    if let Some(rs) = v.get("record_separator") {
        if rs.is_null() {
            fmt = fmt.with_record_separator_str(None)?;
        } else if let Some(s) = rs.as_str() {
            fmt = fmt.with_record_separator_str(Some(s.to_string()))?;
        }
    }

    if let Some(ns) = v.get("null_string") {
        if ns.is_null() {
            fmt = fmt.with_null_string(None)?;
        } else if let Some(s) = ns.as_str() {
            fmt = fmt.with_null_string(Some(s.to_string()))?;
        }
    }

    if let Some(h) = v.get("header") {
        if !h.is_null() {
            if let Some(arr) = h.as_array() {
                let hdr: Vec<String> = arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect();
                fmt = fmt.with_header(Some(hdr))?;
            }
        }
    }

    if let Some(b) = v["skip_header_record"].as_bool() {
        fmt = fmt.with_skip_header_record(b)?;
    }
    if let Some(b) = v["ignore_header_case"].as_bool() {
        fmt = fmt.with_ignore_header_case(b)?;
    }
    if let Some(b) = v["allow_missing_column_names"].as_bool() {
        fmt = fmt.with_allow_missing_column_names(b)?;
    }
    if let Some(b) = v["trailing_delimiter"].as_bool() {
        fmt = fmt.with_trailing_delimiter(b)?;
    }
    if let Some(b) = v["trim"].as_bool() {
        fmt = fmt.with_trim(b)?;
    }

    if let Some(hc) = v.get("header_comments") {
        if hc.is_null() {
            fmt = fmt.with_header_comments(None)?;
        } else if let Some(arr) = hc.as_array() {
            let comments: Vec<String> = arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect();
            fmt = fmt.with_header_comments(Some(comments))?;
        }
    }

    Ok(fmt)
}
