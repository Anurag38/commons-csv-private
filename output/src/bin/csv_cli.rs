use std::io::{self, Read};
use std::time::Instant;
use serde::Deserialize;
use serde_json::{json, Value};
use commons_csv::{CSVFormat, QuoteMode, CSVPrinter, CSVParser};

/// Helper: deserialize a field that can be absent, null, or a string.
/// - absent        => None          (do not override the format default)
/// - null          => Some(None)    (explicitly clear the field)
/// - "x"           => Some(Some("x")) (set to the given value)
mod nullable_field {
    use serde::{Deserialize, Deserializer};
    use serde_json::Value;
    pub fn deserialize<'de, D>(d: D) -> Result<Option<Option<Value>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let v = Value::deserialize(d)?;
        if v.is_null() {
            Ok(Some(None))
        } else {
            Ok(Some(Some(v)))
        }
    }
    pub fn default_absent() -> Option<Option<Value>> {
        None
    }
}

/// Format configuration from the JSON job.
#[derive(Debug, Deserialize, Default)]
struct FormatSpec {
    preset: Option<String>,
    delimiter: Option<String>,
    #[serde(default = "nullable_field::default_absent", deserialize_with = "nullable_field::deserialize", skip_serializing_if = "Option::is_none")]
    quote: Option<Option<Value>>,   // None=absent, Some(None)=null, Some(Some(v))=value
    #[serde(default = "nullable_field::default_absent", deserialize_with = "nullable_field::deserialize", skip_serializing_if = "Option::is_none")]
    escape: Option<Option<Value>>,
    #[serde(rename = "commentMarker", default = "nullable_field::default_absent", deserialize_with = "nullable_field::deserialize", skip_serializing_if = "Option::is_none")]
    comment_marker: Option<Option<Value>>,
    #[serde(rename = "recordSeparator")]
    record_separator: Option<String>,
    #[serde(rename = "nullString", default = "nullable_field::default_absent", deserialize_with = "nullable_field::deserialize", skip_serializing_if = "Option::is_none")]
    null_string: Option<Option<Value>>,
    #[serde(rename = "ignoreSurroundingSpaces")]
    ignore_surrounding_spaces: Option<bool>,
    #[serde(rename = "ignoreEmptyLines")]
    ignore_empty_lines: Option<bool>,
    trim: Option<bool>,
    #[serde(rename = "trailingDelimiter")]
    trailing_delimiter: Option<bool>,
    #[serde(rename = "quoteMode")]
    quote_mode: Option<Value>,
    header: Option<Value>,      // null | [] | ["a","b"]
    #[serde(rename = "skipHeaderRecord")]
    skip_header_record: Option<bool>,
    #[serde(rename = "ignoreHeaderCase")]
    ignore_header_case: Option<bool>,
    #[serde(rename = "allowMissingColumnNames")]
    allow_missing_column_names: Option<bool>,
    #[serde(rename = "firstRecordAsHeader")]
    first_record_as_header: Option<bool>,
    #[serde(rename = "headerComments")]
    header_comments: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct Job {
    op: String,
    format: Option<FormatSpec>,
    input: Option<String>,
    rows: Option<Vec<Vec<Value>>>,
    values: Option<Vec<Value>>,
    query: Option<Value>,
    iterations: Option<usize>,
}

fn parse_char(v: &Value) -> Option<char> {
    v.as_str().and_then(|s| s.chars().next())
}

fn build_format(spec: &FormatSpec) -> CSVFormat {
    // Start from preset
    let preset = spec.preset.as_deref().unwrap_or("DEFAULT");
    let mut fmt = CSVFormat::value_of(preset).unwrap_or_else(CSVFormat::default_format);

    if let Some(d) = &spec.delimiter {
        if let Some(c) = d.chars().next() {
            fmt = fmt.with_delimiter(c);
        }
    }

    match &spec.quote {
        None => {} // absent: keep preset default
        Some(None) => { fmt = fmt.with_quote_opt(None); } // explicit null: clear
        Some(Some(q)) => { if let Some(c) = parse_char(q) { fmt = fmt.with_quote(c); } }
    }

    match &spec.escape {
        None => {}
        Some(None) => { fmt = fmt.with_escape_opt(None); }
        Some(Some(e)) => { if let Some(c) = parse_char(e) { fmt = fmt.with_escape(c); } }
    }

    match &spec.comment_marker {
        None => {}
        Some(None) => { fmt = fmt.with_comment_marker_opt(None); }
        Some(Some(cm)) => { if let Some(c) = parse_char(cm) { fmt = fmt.with_comment_marker(c); } }
    }

    if let Some(rs) = &spec.record_separator {
        fmt = fmt.with_record_separator_str(rs);
    }

    match &spec.null_string {
        None => {}
        Some(None) => { fmt = fmt.with_null_string_opt(None); }
        Some(Some(ns)) => { if let Some(s) = ns.as_str() { fmt = fmt.with_null_string(s); } }
    }

    if let Some(v) = spec.ignore_surrounding_spaces {
        fmt = fmt.with_ignore_surrounding_spaces(v);
    }
    if let Some(v) = spec.ignore_empty_lines {
        fmt = fmt.with_ignore_empty_lines(v);
    }
    if let Some(v) = spec.trim {
        fmt = fmt.with_trim(v);
    }
    if let Some(v) = spec.trailing_delimiter {
        fmt = fmt.with_trailing_delimiter(v);
    }
    if let Some(v) = spec.skip_header_record {
        fmt = fmt.with_skip_header_record(v);
    }
    if let Some(v) = spec.ignore_header_case {
        fmt = fmt.with_ignore_header_case(v);
    }
    if let Some(v) = spec.allow_missing_column_names {
        fmt = fmt.with_allow_missing_column_names(v);
    }

    if let Some(qm) = &spec.quote_mode {
        if qm.is_null() {
            fmt = fmt.with_quote_mode_opt(None);
        } else if let Some(s) = qm.as_str() {
            let mode = match s {
                "ALL" => Some(QuoteMode::All),
                "ALL_NON_NULL" => Some(QuoteMode::AllNonNull),
                "MINIMAL" => Some(QuoteMode::Minimal),
                "NON_NUMERIC" => Some(QuoteMode::NonNumeric),
                "NONE" => Some(QuoteMode::None),
                _ => None,
            };
            fmt = fmt.with_quote_mode_opt(mode);
        }
    }

    if let Some(h) = &spec.header {
        if h.is_null() {
            fmt = fmt.with_header_opt(None);
        } else if let Some(arr) = h.as_array() {
            let headers: Vec<String> = arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            fmt = fmt.with_header(headers);
        }
    }

    if let Some(hc) = &spec.header_comments {
        if hc.is_null() {
            fmt = fmt.with_header_comments_opt(None);
        } else if let Some(arr) = hc.as_array() {
            let comments: Vec<String> = arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            fmt = fmt.with_header_comments(comments);
        }
    }

    if spec.first_record_as_header.unwrap_or(false) {
        fmt = fmt.with_first_record_as_header();
    }

    fmt
}

fn handle_parse(fmt: CSVFormat, input: String) -> Value {
    let cursor = std::io::Cursor::new(input.into_bytes());
    let mut parser = match CSVParser::new(cursor, fmt) {
        Ok(p) => p,
        Err(e) => return json!({"error": e.to_string()}),
    };

    let records = match parser.get_records() {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}),
    };

    let first_eol = parser.get_first_end_of_line().map(|s| s.to_string());
    let header_map = parser.get_header_map();
    let eol = first_eol;

    let records_json: Vec<Value> = records.iter().map(|rec| {
        let values: Vec<Value> = rec.iter()
            .map(|v| match v {
                None => Value::Null,
                Some(s) => Value::String(s.to_string()),
            })
            .collect();
        json!({
            "values": values,
            "recordNumber": rec.get_record_number(),
            "comment": rec.get_comment(),
            "characterPosition": rec.get_character_position(),
        })
    }).collect();

    let header_map_json = match header_map {
        None => Value::Null,
        Some(m) => {
            let mut obj = serde_json::Map::new();
            for (k, v) in m {
                obj.insert(k.clone(), json!(v));
            }
            Value::Object(obj)
        }
    };

    json!({
        "records": records_json,
        "headerMap": header_map_json,
        "firstEol": eol,
    })
}

fn handle_print(fmt: CSVFormat, rows: Vec<Vec<Value>>) -> Value {
    let buf: Vec<u8> = Vec::new();
    let mut printer = match CSVPrinter::new(buf, fmt) {
        Ok(p) => p,
        Err(e) => return json!({"error": e.to_string()}),
    };
    for row in &rows {
        // Convert JSON values to Option<String> to hold owned strings
        let owned: Vec<Option<String>> = row.iter().map(|v| {
            if v.is_null() { None } else { v.as_str().map(|s| s.to_string()) }
        }).collect();
        let refs: Vec<Option<&str>> = owned.iter().map(|o| o.as_deref()).collect();
        if let Err(e) = printer.print_record(&refs) {
            return json!({"error": e.to_string()});
        }
    }
    let out = printer.get_out();
    match std::str::from_utf8(out) {
        Ok(s) => json!({"output": s}),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn handle_getters(fmt: CSVFormat) -> Value {
    let qm_str = fmt.quote_mode().map(|qm| match qm {
        QuoteMode::All => "ALL",
        QuoteMode::AllNonNull => "ALL_NON_NULL",
        QuoteMode::Minimal => "MINIMAL",
        QuoteMode::NonNumeric => "NON_NUMERIC",
        QuoteMode::None => "NONE",
    });

    json!({
        "delimiter": fmt.delimiter().to_string(),
        "quote": fmt.quote_character().map(|c| c.to_string()),
        "escape": fmt.escape_character().map(|c| c.to_string()),
        "commentMarker": fmt.comment_marker().map(|c| c.to_string()),
        "recordSeparator": fmt.record_separator(),
        "nullString": fmt.null_string(),
        "quoteMode": qm_str,
        "ignoreEmptyLines": fmt.ignore_empty_lines(),
        "ignoreSurroundingSpaces": fmt.ignore_surrounding_spaces(),
        "trim": fmt.trim(),
        "trailingDelimiter": fmt.trailing_delimiter(),
        "skipHeaderRecord": fmt.skip_header_record(),
        "ignoreHeaderCase": fmt.ignore_header_case(),
        "allowMissingColumnNames": fmt.allow_missing_column_names(),
        "header": fmt.header().map(|h| h.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
        "headerComments": fmt.header_comments().map(|c| c.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
        "isQuoteCharacterSet": fmt.is_quote_character_set(),
        "isEscapeCharacterSet": fmt.is_escape_character_set(),
        "isCommentMarkerSet": fmt.is_comment_marker_set(),
        "isNullStringSet": fmt.is_null_string_set(),
    })
}

fn handle_format(fmt: CSVFormat, values: Vec<Value>) -> Value {
    let owned: Vec<Option<String>> = values.iter().map(|v| {
        if v.is_null() { None } else { v.as_str().map(|s| s.to_string()) }
    }).collect();
    let refs: Vec<Option<&str>> = owned.iter().map(|o| o.as_deref()).collect();
    match fmt.format(&refs) {
        Ok(s) => json!({"output": s}),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn handle_record(fmt: CSVFormat, input: String, query: Value) -> Value {
    let cursor = std::io::Cursor::new(input.into_bytes());
    let mut parser = match CSVParser::new(cursor, fmt) {
        Ok(p) => p,
        Err(e) => return json!({"error": e.to_string()}),
    };

    let records = match parser.get_records() {
        Ok(r) => r,
        Err(e) => return json!({"error": e.to_string()}),
    };

    let rec = match records.into_iter().next() {
        Some(r) => r,
        None => return json!({"error": "no records in input"}),
    };

    // Build toMap: column name -> value (null if missing)
    let to_map_raw = rec.to_map();
    let to_map_json = {
        let mut obj = serde_json::Map::new();
        for (k, v) in &to_map_raw {
            obj.insert(k.clone(), match v {
                None => Value::Null,
                Some(s) => Value::String(s.clone()),
            });
        }
        Value::Object(obj)
    };

    // Get header names in column order from the parser's header map.
    let header_names_in_order: Vec<String> = {
        let hmap = parser.get_header_map_copy();
        if let Some(mapping) = hmap {
            let mut pairs: Vec<(String, usize)> = mapping.into_iter().collect();
            pairs.sort_by_key(|&(_, idx)| idx);
            pairs.into_iter().map(|(k, _)| k).collect()
        } else {
            vec![]
        }
    };

    // get.byIndex: all values 0..size
    let by_index_json = {
        let arr: Vec<Value> = (0..rec.size()).map(|i| {
            match rec.get(i) {
                Some(s) => Value::String(s.to_string()),
                None => Value::Null,
            }
        }).collect();
        Value::Array(arr)
    };

    // get.byName: header name -> value for each header in column order
    let by_name_json = {
        let mut obj = serde_json::Map::new();
        for name in &header_names_in_order {
            let val = match rec.get_by_name(name.as_str()) {
                Ok(Some(s)) => Value::String(s.to_string()),
                Ok(None) => Value::Null,
                Err(_) => Value::Null,
            };
            obj.insert(name.to_string(), val);
        }
        Value::Object(obj)
    };

    // isMapped: header name -> bool for each header in column order
    let is_mapped_json = {
        let mut obj = serde_json::Map::new();
        for name in &header_names_in_order {
            obj.insert(name.to_string(), json!(rec.is_mapped(name.as_str())));
        }
        Value::Object(obj)
    };

    // isSet: header name -> bool for each header in column order
    let is_set_json = {
        let mut obj = serde_json::Map::new();
        for name in &header_names_in_order {
            obj.insert(name.to_string(), json!(rec.is_set(name.as_str())));
        }
        Value::Object(obj)
    };

    json!({
        "toMap": to_map_json,
        "size": rec.size(),
        "isConsistent": rec.is_consistent(),
        "get": {
            "byName": by_name_json,
            "byIndex": by_index_json,
        },
        "isMapped": is_mapped_json,
        "isSet": is_set_json,
    })
}

fn parse_input_once(fmt: &CSVFormat, input: &str) -> Result<usize, String> {
    let cursor = std::io::Cursor::new(input.as_bytes());
    let mut parser = CSVParser::new(cursor, fmt.clone())
        .map_err(|e| e.to_string())?;
    let records = parser.get_records().map_err(|e| e.to_string())?;
    Ok(records.len())
}

fn handle_perf(fmt: CSVFormat, input: String, iterations: usize) -> Value {
    let mut timings: Vec<f64> = Vec::with_capacity(iterations);
    let mut record_count = 0usize;

    for i in 0..iterations {
        let start = Instant::now();
        match parse_input_once(&fmt, &input) {
            Ok(count) => {
                record_count = count;
            }
            Err(e) => return json!({"error": e}),
        }
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        timings.push(elapsed);
    }

    // Compute median
    let mut sorted = timings.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = if sorted.is_empty() {
        0.0
    } else if sorted.len() % 2 == 1 {
        sorted[sorted.len() / 2]
    } else {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
    };

    json!({
        "records": record_count,
        "candidate_ms": timings,
        "median_ms": median,
    })
}

fn main() {
    let mut buf = String::new();
    io::stdin().read_to_string(&mut buf).expect("failed to read stdin");

    let job: Job = serde_json::from_str(&buf).expect("failed to parse job JSON");
    let fmt = build_format(job.format.as_ref().unwrap_or(&FormatSpec::default()));

    let result = match job.op.as_str() {
        "parse" => handle_parse(fmt, job.input.unwrap_or_default()),
        "print" => handle_print(fmt, job.rows.unwrap_or_default()),
        "getters" => handle_getters(fmt),
        "format" => handle_format(fmt, job.values.unwrap_or_default()),
        "record" => handle_record(fmt, job.input.unwrap_or_default(), job.query.unwrap_or(Value::Null)),
        "perf" => handle_perf(fmt, job.input.unwrap_or_default(), job.iterations.unwrap_or(1)),
        op => json!({"error": format!("unknown op: {}", op)}),
    };

    println!("{}", serde_json::to_string(&result).expect("failed to serialize result"));
}
