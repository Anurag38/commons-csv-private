// csv-oracle: implements the CANDIDATE_PROTOCOL for differential testing.
// See output/CANDIDATE_PROTOCOL.md for spec.

use std::io::{self, BufRead, Write};
use std::time::Instant;

use commons_csv::{
    CsvFormat, CsvFormatBuilder, CsvParser, CsvPrinter, DuplicateHeaderMode, Predefined, QuoteMode,
};
use serde_json::{json, Value};

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // perf subcommand: csv-oracle perf <file> <iters>
    if args.len() >= 2 && args[1] == "perf" {
        if args.len() < 4 {
            eprintln!("Usage: csv-oracle perf <file> <iters>");
            std::process::exit(1);
        }
        let file = &args[2];
        let iters: usize = args[3].parse().expect("iters must be a number");
        run_perf(file, iters);
        return;
    }

    // Line protocol: NDJSON on stdin
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("Error reading stdin: {}", e);
                break;
            }
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Failed to parse request JSON: {}", e);
                continue;
            }
        };

        let response = handle_request(&request);
        let response_str = serialize_json(&response);
        out.write_all(response_str.as_bytes()).unwrap();
        out.write_all(b"\n").unwrap();
        out.flush().unwrap();
    }
}

fn handle_request(req: &Value) -> Value {
    let id = req.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let op = req.get("op").and_then(|v| v.as_str()).unwrap_or("");

    match op {
        "parse" => handle_parse(&id, req),
        "print" => handle_print(&id, req),
        _ => {
            json!({
                "id": id,
                "ok": false,
                "error": "IllegalArgumentException",
                "records": [],
                "headerNames": null
            })
        }
    }
}

fn build_format(format_obj: Option<&Value>) -> Result<CsvFormat, String> {
    // Start from predefined or DEFAULT
    let base_format = if let Some(fobj) = format_obj {
        let predefined = fobj.get("predefined").and_then(|v| v.as_str());
        match predefined {
            Some("DEFAULT") | None => CsvFormatBuilder::default(),
            Some(name) => {
                let pred = parse_predefined(name)?;
                CsvFormatBuilder::from_format(&pred.format())
            }
        }
    } else {
        CsvFormatBuilder::default()
    };

    let fobj = match format_obj {
        Some(v) => v,
        None => return Ok(base_format.get()),
    };

    let mut builder = base_format;

    // Apply only keys that are present in the format object
    if let Some(obj) = fobj.as_object() {
        for (key, val) in obj {
            match key.as_str() {
                "predefined" => {} // already handled
                "delimiter" => {
                    if let Some(s) = val.as_str() {
                        builder = builder.set_delimiter(s);
                    }
                }
                "quote" => {
                    if val.is_null() {
                        builder = builder.set_quote(None);
                    } else if let Some(s) = val.as_str() {
                        let ch = if s.is_empty() { None } else { s.chars().next() };
                        builder = builder.set_quote(ch);
                    }
                }
                "escape" => {
                    if val.is_null() {
                        builder = builder.set_escape(None);
                    } else if let Some(s) = val.as_str() {
                        let ch = if s.is_empty() { None } else { s.chars().next() };
                        builder = builder.set_escape(ch);
                    }
                }
                "commentMarker" => {
                    if val.is_null() {
                        builder = builder.set_comment_marker(None);
                    } else if let Some(s) = val.as_str() {
                        let ch = if s.is_empty() { None } else { s.chars().next() };
                        builder = builder.set_comment_marker(ch);
                    }
                }
                "recordSeparator" => {
                    if val.is_null() {
                        builder = builder.set_record_separator(None);
                    } else if let Some(s) = val.as_str() {
                        builder = builder.set_record_separator(Some(s.to_string()));
                    }
                }
                "nullString" => {
                    if val.is_null() {
                        builder = builder.set_null_string(None);
                    } else if let Some(s) = val.as_str() {
                        builder = builder.set_null_string(Some(s.to_string()));
                    }
                }
                "quoteMode" => {
                    if val.is_null() {
                        builder = builder.set_quote_mode(None);
                    } else if let Some(s) = val.as_str() {
                        let qm = parse_quote_mode(s)?;
                        builder = builder.set_quote_mode(Some(qm));
                    }
                }
                "ignoreEmptyLines" => {
                    if let Some(b) = val.as_bool() {
                        builder = builder.set_ignore_empty_lines(b);
                    }
                }
                "ignoreSurroundingSpaces" => {
                    if let Some(b) = val.as_bool() {
                        builder = builder.set_ignore_surrounding_spaces(b);
                    }
                }
                "trim" => {
                    if let Some(b) = val.as_bool() {
                        builder = builder.set_trim(b);
                    }
                }
                "trailingDelimiter" => {
                    if let Some(b) = val.as_bool() {
                        builder = builder.set_trailing_delimiter(b);
                    }
                }
                "skipHeaderRecord" => {
                    if let Some(b) = val.as_bool() {
                        builder = builder.set_skip_header_record(b);
                    }
                }
                "allowMissingColumnNames" => {
                    if let Some(b) = val.as_bool() {
                        builder = builder.set_allow_missing_column_names(b);
                    }
                }
                "ignoreHeaderCase" => {
                    if let Some(b) = val.as_bool() {
                        builder = builder.set_ignore_header_case(b);
                    }
                }
                "duplicateHeaderMode" => {
                    if let Some(s) = val.as_str() {
                        let dhm = parse_dup_header_mode(s)?;
                        builder = builder.set_duplicate_header_mode(dhm);
                    }
                }
                "header" => {
                    if val.is_null() {
                        builder = builder.set_header(None);
                    } else if let Some(arr) = val.as_array() {
                        if arr.is_empty() {
                            // auto: read first line as header
                            builder = builder.set_header(Some(vec![]));
                        } else {
                            let headers: Vec<String> = arr
                                .iter()
                                .map(|v| {
                                    if v.is_null() {
                                        String::new()
                                    } else {
                                        v.as_str().unwrap_or("").to_string()
                                    }
                                })
                                .collect();
                            builder = builder.set_header(Some(headers));
                        }
                    }
                }
                "headerComments" => {
                    if val.is_null() {
                        builder = builder.set_header_comments(None);
                    } else if let Some(arr) = val.as_array() {
                        let comments: Vec<String> = arr
                            .iter()
                            .map(|v| v.as_str().unwrap_or("").to_string())
                            .collect();
                        builder = builder.set_header_comments(Some(comments));
                    }
                }
                "lenientEof" => {
                    if let Some(b) = val.as_bool() {
                        builder = builder.set_lenient_eof(b);
                    }
                }
                "trailingData" => {
                    if let Some(b) = val.as_bool() {
                        builder = builder.set_trailing_data(b);
                    }
                }
                "maxRows" => {
                    if let Some(n) = val.as_u64() {
                        builder = builder.set_max_rows(n as i64);
                    }
                }
                _ => {}
            }
        }
    }

    builder.build().map_err(|e| e.to_string())
}

fn parse_predefined(name: &str) -> Result<Predefined, String> {
    match name {
        "DEFAULT" => Ok(Predefined::Default),
        "RFC4180" => Ok(Predefined::Rfc4180),
        "EXCEL" => Ok(Predefined::Excel),
        "TDF" => Ok(Predefined::Tdf),
        "MYSQL" => Ok(Predefined::Mysql),
        "ORACLE" => Ok(Predefined::Oracle),
        "POSTGRESQL_CSV" => Ok(Predefined::PostgresqlCsv),
        "POSTGRESQL_TEXT" => Ok(Predefined::PostgresqlText),
        "MONGODB_CSV" => Ok(Predefined::MongodbCsv),
        "MONGODB_TSV" => Ok(Predefined::MongodbTsv),
        "INFORMIX_UNLOAD" => Ok(Predefined::InformixUnload),
        "INFORMIX_UNLOAD_CSV" => Ok(Predefined::InformixUnloadCsv),
        _ => Err(format!("Unknown predefined format: {}", name)),
    }
}

fn parse_quote_mode(s: &str) -> Result<QuoteMode, String> {
    match s {
        "ALL" => Ok(QuoteMode::All),
        "ALL_NON_NULL" => Ok(QuoteMode::AllNonNull),
        "MINIMAL" => Ok(QuoteMode::Minimal),
        "NON_NUMERIC" => Ok(QuoteMode::NonNumeric),
        "NONE" => Ok(QuoteMode::None),
        _ => Err(format!("Unknown quote mode: {}", s)),
    }
}

fn parse_dup_header_mode(s: &str) -> Result<DuplicateHeaderMode, String> {
    match s {
        "ALLOW_ALL" => Ok(DuplicateHeaderMode::AllowAll),
        "ALLOW_EMPTY" => Ok(DuplicateHeaderMode::AllowEmpty),
        "DISALLOW" => Ok(DuplicateHeaderMode::Disallow),
        _ => Err(format!("Unknown duplicate header mode: {}", s)),
    }
}

fn handle_parse(id: &str, req: &Value) -> Value {
    let format_obj = req.get("format");
    let input = req.get("input").and_then(|v| v.as_str()).unwrap_or("");

    let format = match build_format(format_obj) {
        Ok(f) => f,
        Err(e) => {
            return json!({
                "id": id,
                "ok": false,
                "error": "IllegalArgumentException",
                "records": [],
                "headerNames": null
            });
        }
    };

    let reader = io::Cursor::new(input.as_bytes().to_vec());
    let buf_reader = io::BufReader::new(reader);

    let mut parser = match CsvParser::new(buf_reader, format) {
        Ok(p) => p,
        Err(e) => {
            let err_class = map_error_class(&e);
            return json!({
                "id": id,
                "ok": false,
                "error": err_class,
                "records": [],
                "headerNames": null
            });
        }
    };

    let records_result = parser.get_records();

    let records_vec = match records_result {
        Ok(recs) => recs,
        Err(e) => {
            let err_class = map_error_class(&e);
            return json!({
                "id": id,
                "ok": false,
                "error": err_class,
                "records": [],
                "headerNames": null
            });
        }
    };

    // Get header names (filter out null/blank)
    let header_names_val = match parser.header_names() {
        None => Value::Null,
        Some(names) => {
            let filtered: Vec<Value> = names
                .iter()
                .map(|n| Value::String(n.clone()))
                .collect();
            Value::Array(filtered)
        }
    };

    let header_comment = parser.header_comment().map(|s| s.to_string());
    let trailer_comment = parser.trailer_comment().map(|s| s.to_string());

    let mut records_json = Vec::new();
    for rec in &records_vec {
        let values: Vec<Value> = rec
            .values()
            .iter()
            .map(|v| match v {
                None => Value::Null,
                Some(s) => Value::String(s.clone()),
            })
            .collect();

        let record_json = json!({
            "values": values,
            "comment": rec.comment(),
            "recordNumber": rec.record_number(),
            "characterPosition": rec.character_position(),
            "size": rec.size(),
            "consistent": rec.is_consistent()
        });
        records_json.push(record_json);
    }

    json!({
        "id": id,
        "ok": true,
        "error": null,
        "headerNames": header_names_val,
        "headerComment": header_comment,
        "trailerComment": trailer_comment,
        "records": records_json
    })
}

fn handle_print(id: &str, req: &Value) -> Value {
    let format_obj = req.get("format");
    let records_val = req.get("records");

    let format = match build_format(format_obj) {
        Ok(f) => f,
        Err(_) => {
            return json!({
                "id": id,
                "ok": false,
                "error": "IllegalArgumentException",
                "output": null
            });
        }
    };

    let mut buf: Vec<u8> = Vec::new();
    let mut printer = match CsvPrinter::new(&mut buf, format) {
        Ok(p) => p,
        Err(e) => {
            let err_class = map_error_class(&e);
            return json!({
                "id": id,
                "ok": false,
                "error": err_class,
                "output": null
            });
        }
    };

    if let Some(records_arr) = records_val.and_then(|v| v.as_array()) {
        for row in records_arr {
            if let Some(cols) = row.as_array() {
                let values: Vec<Option<&str>> = cols
                    .iter()
                    .map(|v| {
                        if v.is_null() {
                            None
                        } else {
                            v.as_str()
                        }
                    })
                    .collect();
                if let Err(e) = printer.print_record(&values) {
                    let err_class = map_error_class(&e);
                    return json!({
                        "id": id,
                        "ok": false,
                        "error": err_class,
                        "output": null
                    });
                }
            }
        }
    }

    drop(printer);

    let output = String::from_utf8_lossy(&buf).to_string();

    json!({
        "id": id,
        "ok": true,
        "error": null,
        "output": output
    })
}

fn map_error_class(e: &commons_csv::CsvError) -> &'static str {
    use commons_csv::CsvError;
    match e {
        CsvError::UnterminatedEncapsulatedToken(_)
        | CsvError::InvalidCharAfterEncapsulatedToken(_)
        | CsvError::EofWhileProcessingEscape(_)
        | CsvError::InvalidFormat(_)
        | CsvError::Io(_) => "UncheckedIOException",
        CsvError::MissingColumnName(_) | CsvError::DuplicateHeader(_) | CsvError::InvalidConfig(_) => {
            "IllegalArgumentException"
        }
    }
}

/// Replace invalid UTF-8 sequences in `data` with '?' in-place.
fn make_valid_utf8(data: &mut Vec<u8>) {
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        let n_more = if b & 0x80 == 0 {
            0
        } else if b & 0xE0 == 0xC0 {
            1
        } else if b & 0xF0 == 0xE0 {
            2
        } else if b & 0xF8 == 0xF0 {
            3
        } else {
            // Invalid start byte - replace and skip
            data[i] = b'?';
            i += 1;
            continue;
        };
        // Check continuation bytes
        let mut valid = true;
        for j in 1..=n_more {
            if i + j >= data.len() || (data[i + j] & 0xC0) != 0x80 {
                valid = false;
                break;
            }
        }
        if valid {
            i += 1 + n_more;
        } else {
            data[i] = b'?';
            i += 1;
        }
    }
}

fn run_perf(file: &str, iters: usize) {
    let format = commons_csv::format::default_format();

    // Read file once; fix non-UTF-8 bytes in-place (file may be Latin-1 encoded)
    let mut data_bytes = std::fs::read(file).expect("Failed to read perf file");
    // Replace invalid UTF-8 sequences with '?' to avoid errors in the parser
    make_valid_utf8(&mut data_bytes);

    let mut times: Vec<f64> = Vec::new();
    let mut count = 0usize;

    for i in 0..iters {
        let start = Instant::now();

        let reader = io::BufReader::new(io::Cursor::new(data_bytes.as_slice()));
        let mut parser = CsvParser::new(reader, format.clone()).expect("Failed to create parser");

        // Use iterator for streaming count (avoids collecting into Vec)
        let mut n = 0usize;
        loop {
            match parser.next_record() {
                Ok(Some(_)) => n += 1,
                Ok(None) => break,
                Err(_) => break,
            }
        }

        let elapsed = start.elapsed().as_secs_f64() * 1000.0;

        if i == 0 {
            count = n;
        } else {
            times.push(elapsed);
            count = n;
        }
    }

    // Compute median of non-warmup passes
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median_ms = if times.is_empty() {
        0.0
    } else {
        let mid = times.len() / 2;
        if times.len() % 2 == 0 {
            (times[mid - 1] + times[mid]) / 2.0
        } else {
            times[mid]
        }
    };

    let result = json!({
        "median_ms": median_ms,
        "count": count
    });
    println!("{}", serialize_json(&result));
}

/// Serialize JSON with control character escaping for strings.
fn serialize_json(v: &Value) -> String {
    match v {
        Value::String(s) => {
            let mut out = String::with_capacity(s.len() + 2);
            out.push('"');
            for ch in s.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    '\x08' => out.push_str("\\b"),
                    '\x0C' => out.push_str("\\f"),
                    c if (c as u32) < 0x20 => {
                        out.push_str(&format!("\\u{:04x}", c as u32));
                    }
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        Value::Null => "null".to_string(),
        Value::Bool(b) => if *b { "true".to_string() } else { "false".to_string() },
        Value::Number(n) => n.to_string(),
        Value::Array(arr) => {
            let parts: Vec<String> = arr.iter().map(serialize_json).collect();
            format!("[{}]", parts.join(","))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}:{}", serialize_json(&Value::String(k.clone())), serialize_json(v)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}
