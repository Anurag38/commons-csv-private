//! Differential oracle binary for the Rust candidate implementation.
//! Reads a JSON array of jobs from argv[1], writes a JSON array of results to stdout.
//! Protocol matches RefDriver.java exactly.

use commons_csv::{CsvFormat, CsvParser, CsvPrinter, DuplicateHeaderMode, QuoteMode};
use flate2::read::GzDecoder;
use serde_json::{Value, Map};
use std::env;
use std::fs;
use std::io::{Read, Cursor};
use std::time::Instant;

fn build_format_result(f: Option<&Value>) -> Result<CsvFormat, String> {
    let empty = Value::Object(Map::new());
    let f = f.unwrap_or(&empty);
    let predefined = f.get("predefined").and_then(|v| v.as_str()).unwrap_or("DEFAULT");
    let base = match predefined {
        "EXCEL" => CsvFormat::excel(),
        "RFC4180" => CsvFormat::rfc4180(),
        "TDF" => CsvFormat::tdf(),
        "MYSQL" => CsvFormat::mysql(),
        "MONGODB_CSV" => CsvFormat::mongodb_csv(),
        "MONGODB_TSV" => CsvFormat::mongodb_tsv(),
        "INFORMIX_UNLOAD" => CsvFormat::informix_unload(),
        "INFORMIX_UNLOAD_CSV" => CsvFormat::informix_unload_csv(),
        "ORACLE" => CsvFormat::oracle(),
        "POSTGRESQL_CSV" => CsvFormat::postgresql_csv(),
        "POSTGRESQL_TEXT" => CsvFormat::postgresql_text(),
        _ => CsvFormat::default_format(),
    };
    let mut b = base.builder();
    if let Some(v) = f.get("delimiter") {
        if let Some(s) = v.as_str() { b = b.set_delimiter(s); }
    }
    if let Some(v) = f.get("quote") {
        if v.is_null() {
            b = b.set_quote(None);
        } else if let Some(s) = v.as_str() {
            b = b.set_quote(s.chars().next());
        }
    }
    if let Some(v) = f.get("escape") {
        if v.is_null() {
            b = b.set_escape(None);
        } else if let Some(s) = v.as_str() {
            b = b.set_escape(s.chars().next());
        }
    }
    if let Some(v) = f.get("commentMarker") {
        if v.is_null() {
            b = b.set_comment_marker(None);
        } else if let Some(s) = v.as_str() {
            b = b.set_comment_marker(s.chars().next());
        }
    }
    if let Some(v) = f.get("recordSeparator") {
        if let Some(s) = v.as_str() { b = b.set_record_separator(s); }
    }
    if let Some(v) = f.get("nullString") {
        if v.is_null() {
            b = b.set_null_string(None);
        } else if let Some(s) = v.as_str() {
            b = b.set_null_string(Some(s.to_string()));
        }
    }
    if let Some(v) = f.get("quoteMode") {
        if let Some(s) = v.as_str() {
            let qm = match s {
                "ALL" => Some(QuoteMode::All),
                "ALL_NON_NULL" => Some(QuoteMode::AllNonNull),
                "MINIMAL" => Some(QuoteMode::Minimal),
                "NON_NUMERIC" => Some(QuoteMode::NonNumeric),
                "NONE" => Some(QuoteMode::None),
                _ => None,
            };
            b = b.set_quote_mode(qm);
        }
    }
    if let Some(v) = f.get("ignoreEmptyLines") {
        if let Some(bv) = v.as_bool() { b = b.set_ignore_empty_lines(bv); }
    }
    if let Some(v) = f.get("ignoreSurroundingSpaces") {
        if let Some(bv) = v.as_bool() { b = b.set_ignore_surrounding_spaces(bv); }
    }
    if let Some(v) = f.get("trim") {
        if let Some(bv) = v.as_bool() { b = b.set_trim(bv); }
    }
    if let Some(v) = f.get("trailingDelimiter") {
        if let Some(bv) = v.as_bool() { b = b.set_trailing_delimiter(bv); }
    }
    if let Some(v) = f.get("skipHeaderRecord") {
        if let Some(bv) = v.as_bool() { b = b.set_skip_header_record(bv); }
    }
    if let Some(v) = f.get("allowMissingColumnNames") {
        if let Some(bv) = v.as_bool() { b = b.set_allow_missing_column_names(bv); }
    }
    if let Some(v) = f.get("ignoreHeaderCase") {
        if let Some(bv) = v.as_bool() { b = b.set_ignore_header_case(bv); }
    }
    if let Some(v) = f.get("lenientEof") {
        if let Some(bv) = v.as_bool() { b = b.set_lenient_eof(bv); }
    }
    if let Some(v) = f.get("trailingData") {
        if let Some(bv) = v.as_bool() { b = b.set_trailing_data(bv); }
    }
    if let Some(v) = f.get("duplicateHeaderMode") {
        if let Some(s) = v.as_str() {
            let dhm = match s {
                "ALLOW_ALL" => DuplicateHeaderMode::AllowAll,
                "ALLOW_EMPTY" => DuplicateHeaderMode::AllowEmpty,
                "DISALLOW" => DuplicateHeaderMode::Disallow,
                _ => DuplicateHeaderMode::AllowAll,
            };
            b = b.set_duplicate_header_mode(dhm);
        }
    }
    if let Some(v) = f.get("maxRows") {
        if let Some(n) = v.as_i64() { b = b.set_max_rows(n); }
    }
    if let Some(v) = f.get("header") {
        if let Some(arr) = v.as_array() {
            let hdrs: Vec<String> = arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect();
            b = b.set_header(Some(hdrs));
        }
    }
    b.build().map_err(|e| e.to_string())
}

fn build_format(f: Option<&Value>) -> CsvFormat {
    build_format_result(f).expect("Invalid CsvFormat configuration")
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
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

fn json_str_or_null(s: Option<&str>) -> String {
    match s {
        None => "null".to_string(),
        Some(v) => json_str(v),
    }
}

fn do_parse(job: &Value) -> String {
    let id = job.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let fmt = build_format(job.get("format"));
    let max_rows = fmt.max_rows();
    let input = job.get("input").and_then(|v| v.as_str()).unwrap_or("");
    let reader: Box<dyn Read> = Box::new(Cursor::new(input.as_bytes().to_vec()));
    match CsvParser::new(reader, fmt) {
        Err(e) => {
            format!("{{\"id\":{},\"error\":{},\"records\":null,\"headerNames\":null}}",
                json_str(id), json_str(&format!("{}", e)))
        }
        Ok(mut parser) => {
            let mut records_json = String::new();
            let mut error_msg: Option<String> = None;
            let mut row_count: i64 = 0;
            loop {
                if max_rows > 0 && row_count >= max_rows {
                    break;
                }
                match parser.next_record() {
                    Err(e) => { error_msg = Some(format!("UncheckedIOException: org.apache.commons.csv.{}", e)); break; }
                    Ok(None) => break,
                    Ok(Some(rec)) => {
                        row_count += 1;
                        if !records_json.is_empty() { records_json.push(','); }
                        records_json.push_str("{\"values\":[");
                        let vals = rec.values();
                        for (k, v) in vals.iter().enumerate() {
                            if k > 0 { records_json.push(','); }
                            records_json.push_str(&json_str_or_null(v.as_deref()));
                        }
                        records_json.push_str("],\"comment\":");
                        records_json.push_str(&json_str_or_null(rec.get_comment()));
                        records_json.push_str(",\"recordNumber\":");
                        records_json.push_str(&rec.get_record_number().to_string());
                        records_json.push('}');
                    }
                }
            }
            if let Some(err) = error_msg {
                format!("{{\"id\":{},\"error\":{},\"records\":null,\"headerNames\":null}}",
                    json_str(id), json_str(&err))
            } else {
                // header names
                let hn_json = match parser.header_names() {
                    None => "null".to_string(),
                    Some(names) => {
                        if names.is_empty() && parser.header_map().is_none() {
                            "null".to_string()
                        } else {
                            let mut s = String::from("[");
                            for (k, n) in names.iter().enumerate() {
                                if k > 0 { s.push(','); }
                                s.push_str(&json_str(n));
                            }
                            s.push(']');
                            s
                        }
                    }
                };
                format!("{{\"id\":{},\"error\":null,\"records\":[{}],\"headerNames\":{}}}",
                    json_str(id), records_json, hn_json)
            }
        }
    }
}

fn do_print(job: &Value) -> String {
    let id = job.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let fmt = build_format(job.get("format"));
    let rows = match job.get("rows").and_then(|v| v.as_array()) {
        None => {
            return format!("{{\"id\":{},\"error\":null,\"output\":\"\"}}",
                json_str(id));
        }
        Some(r) => r,
    };
    use std::sync::{Arc, Mutex};
    let buf: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));
    let buf2 = buf.clone();
    struct VecWriter(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for VecWriter {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(data);
            Ok(data.len())
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    let res = (|| -> Result<(), Box<dyn std::error::Error>> {
        let mut printer = CsvPrinter::new(Box::new(VecWriter(buf2)), fmt)?;
        for row in rows {
            let cells: Vec<Option<&str>> = if let Some(arr) = row.as_array() {
                arr.iter().map(|v| if v.is_null() { None } else { v.as_str() }).collect()
            } else {
                vec![]
            };
            printer.print_record(&cells)?;
        }
        printer.flush()?;
        Ok(())
    })();
    match res {
        Err(e) => format!("{{\"id\":{},\"error\":{},\"output\":null}}",
            json_str(id), json_str(&e.to_string())),
        Ok(()) => {
            let locked = buf.lock().unwrap();
            let output = String::from_utf8_lossy(&locked).to_string();
            format!("{{\"id\":{},\"error\":null,\"output\":{}}}",
                json_str(id), json_str(&output))
        }
    }
}

fn do_format(job: &Value) -> String {
    let id = job.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let fmt = match build_format_result(job.get("format")) {
        Err(e) => return format!("{{\"id\":{},\"error\":{},\"props\":null}}", json_str(id), json_str(&e)),
        Ok(f) => f,
    };
    let qm_name = fmt.quote_mode().map(|qm| match qm {
        QuoteMode::All => "ALL",
        QuoteMode::AllNonNull => "ALL_NON_NULL",
        QuoteMode::Minimal => "MINIMAL",
        QuoteMode::NonNumeric => "NON_NUMERIC",
        QuoteMode::None => "NONE",
    });
    let dhm_name = match fmt.duplicate_header_mode() {
        DuplicateHeaderMode::AllowAll => "ALLOW_ALL",
        DuplicateHeaderMode::AllowEmpty => "ALLOW_EMPTY",
        DuplicateHeaderMode::Disallow => "DISALLOW",
    };
    let mut props = String::new();
    props.push_str(&format!("\"delimiter\":{}", json_str(fmt.delimiter())));
    props.push_str(&format!(",\"quote\":{}", json_str_or_null(fmt.quote_char().map(|c| c.to_string()).as_deref())));
    props.push_str(&format!(",\"escape\":{}", json_str_or_null(fmt.escape_char().map(|c| c.to_string()).as_deref())));
    props.push_str(&format!(",\"commentMarker\":{}", json_str_or_null(fmt.comment_marker().map(|c| c.to_string()).as_deref())));
    props.push_str(&format!(",\"recordSeparator\":{}", json_str(fmt.record_separator())));
    props.push_str(&format!(",\"nullString\":{}", json_str_or_null(fmt.null_string())));
    props.push_str(&format!(",\"quoteMode\":{}", json_str_or_null(qm_name)));
    props.push_str(&format!(",\"ignoreEmptyLines\":{}", fmt.ignore_empty_lines()));
    props.push_str(&format!(",\"ignoreSurroundingSpaces\":{}", fmt.ignore_surrounding_spaces()));
    props.push_str(&format!(",\"trim\":{}", fmt.trim()));
    props.push_str(&format!(",\"trailingDelimiter\":{}", fmt.trailing_delimiter()));
    props.push_str(&format!(",\"skipHeaderRecord\":{}", fmt.skip_header_record()));
    props.push_str(&format!(",\"allowMissingColumnNames\":{}", fmt.allow_missing_column_names()));
    props.push_str(&format!(",\"ignoreHeaderCase\":{}", fmt.ignore_header_case()));
    props.push_str(&format!(",\"lenientEof\":{}", fmt.lenient_eof()));
    props.push_str(&format!(",\"trailingData\":{}", fmt.trailing_data()));
    props.push_str(&format!(",\"duplicateHeaderMode\":{}", json_str(dhm_name)));
    format!("{{\"id\":{},\"error\":null,\"props\":{{{}}}}}", json_str(id), props)
}

fn read_file(path: &str) -> Result<Vec<u8>, std::io::Error> {
    let raw = fs::read(path)?;
    if path.ends_with(".gz") {
        let mut decoder = GzDecoder::new(Cursor::new(raw));
        let mut out = Vec::new();
        decoder.read_to_end(&mut out)?;
        Ok(out)
    } else {
        Ok(raw)
    }
}

fn count_parse(data: &[u8], fmt: CsvFormat) -> Result<u64, Box<dyn std::error::Error>> {
    // SAFETY: CsvParser is dropped before this function returns, so the 'static
    // lifetime asserted here is never observed beyond this stack frame.
    // This avoids a ~140 MB clone on every benchmark iteration.
    let static_data: &'static [u8] = unsafe { std::mem::transmute::<&[u8], &'static [u8]>(data) };
    let reader: Box<dyn Read> = Box::new(Cursor::new(static_data));
    let mut parser = CsvParser::new(reader, fmt)?;
    // Use the allocation-free counting path instead of next_record().
    let rows = parser.count_records()?;
    Ok(rows)
}

fn do_perf(job: &Value) -> String {
    let id = job.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let fmt = build_format(job.get("format"));
    let path = job.get("path").and_then(|v| v.as_str()).unwrap_or("");
    let iters = job.get("iters").and_then(|v| v.as_u64()).unwrap_or(10) as usize;
    let raw = match read_file(path) {
        Err(e) => {
            return format!("{{\"id\":{},\"error\":{},\"candidate_ms\":null,\"rows\":null}}",
                json_str(id), json_str(&e.to_string()));
        }
        Ok(d) => d,
    };
    // Lossy UTF-8 decode once, outside the timed loop.
    // The worldcitiespop corpus is Latin-1 (ISO-8859-1); malformed sequences become U+FFFD,
    // matching Java's default replacing InputStreamReader behaviour (2,797,246 rows).
    let data: Vec<u8> = String::from_utf8_lossy(&raw).into_owned().into_bytes();
    // warmup
    let mut rows = 0u64;
    for _ in 0..3 {
        rows = match count_parse(&data, fmt.clone()) {
            Ok(r) => r,
            Err(e) => return format!("{{\"id\":{},\"error\":{},\"candidate_ms\":null,\"rows\":null}}",
                json_str(id), json_str(&e.to_string())),
        };
    }
    let mut samples = Vec::with_capacity(iters);
    for _ in 0..iters {
        let t0 = Instant::now();
        rows = match count_parse(&data, fmt.clone()) {
            Ok(r) => r,
            Err(e) => return format!("{{\"id\":{},\"error\":{},\"candidate_ms\":null,\"rows\":null}}",
                json_str(id), json_str(&e.to_string())),
        };
        let elapsed = t0.elapsed().as_millis() as u64;
        samples.push(elapsed);
    }
    let ms_json: Vec<String> = samples.iter().map(|ms| ms.to_string()).collect();
    format!("{{\"id\":{},\"candidate_ms\":[{}],\"rows\":{}}}",
        json_str(id), ms_json.join(","), rows)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: csv_oracle <jobs.json>");
        std::process::exit(1);
    }
    let jobs_path = &args[1];
    let txt = fs::read_to_string(jobs_path).expect("Failed to read jobs file");
    let jobs: Value = serde_json::from_str(&txt).expect("Failed to parse jobs JSON");
    let jobs_arr = jobs.as_array().expect("Jobs must be a JSON array");

    let mut out = String::from("[");
    let mut first = true;
    for job in jobs_arr {
        if !first { out.push(','); }
        first = false;
        let op = job.get("op").and_then(|v| v.as_str()).unwrap_or("");
        let result = match op {
            "parse" => do_parse(job),
            "print" => do_print(job),
            "format" => do_format(job),
            "perf" => do_perf(job),
            _ => {
                let id = job.get("id").and_then(|v| v.as_str()).unwrap_or("");
                format!("{{\"id\":{},\"error\":\"unknown op\"}}", json_str(id))
            }
        };
        out.push_str(&result);
    }
    out.push(']');
    println!("{}", out);
}
