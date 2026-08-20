//! CSV differential driver binary — reads JSON from stdin, writes JSON to stdout.
//! Protocol: {"cases":[Case,...]} -> {"results":[Result,...]}

use commons_csv::json::{self, JsonValue};
use commons_csv::format::{Builder, CsvFormat};
use commons_csv::parser::CsvParser;
use commons_csv::printer::CsvPrinter;
use commons_csv::quote_mode::QuoteMode;
use commons_csv::duplicate_header_mode::DuplicateHeaderMode;
use commons_csv::error::CsvError;
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("read stdin");

    let root = match json::parse(&input) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("JSON parse error: {}", e);
            std::process::exit(1);
        }
    };

    let cases = root.get("cases").and_then(|v| v.as_array()).cloned().unwrap_or_default();

    let mut results = Vec::new();
    for case in &cases {
        let id = case.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let op = case.get("op").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let format_spec = case.get("format");
        let result = process_case(&id, &op, format_spec, case);
        results.push(result);
    }

    let output = JsonValue::Object(vec![
        ("results".to_string(), JsonValue::Array(results)),
    ]);
    println!("{}", json::serialize(&output));
}

fn error_result(id: &str, err: &CsvError) -> JsonValue {
    let error_type = err.error_type().to_string();
    let error_msg = err.to_string();
    JsonValue::Object(vec![
        ("id".to_string(), JsonValue::Str(id.to_string())),
        ("ok".to_string(), JsonValue::Bool(false)),
        ("errorType".to_string(), JsonValue::Str(error_type)),
        ("error".to_string(), JsonValue::Str(error_msg)),
    ])
}

fn process_case(id: &str, op: &str, format_spec: Option<&JsonValue>, case: &JsonValue) -> JsonValue {
    // Build format
    let fmt = match build_format(format_spec) {
        Ok(f) => f,
        Err(e) => return error_result(id, &e),
    };

    match op {
        "parse" => op_parse(id, fmt, case),
        "print" => op_print(id, fmt, case),
        "format" => op_format(id, fmt, case),
        "validate" => op_validate(id, fmt),
        _ => JsonValue::Object(vec![
            ("id".to_string(), JsonValue::Str(id.to_string())),
            ("ok".to_string(), JsonValue::Bool(false)),
            ("errorType".to_string(), JsonValue::Str("IllegalArgumentException".to_string())),
            ("error".to_string(), JsonValue::Str(format!("unknown op: {}", op))),
        ]),
    }
}

fn op_validate(id: &str, _fmt: CsvFormat) -> JsonValue {
    // Format already validated by build_format; if we get here it's valid
    JsonValue::Object(vec![
        ("id".to_string(), JsonValue::Str(id.to_string())),
        ("ok".to_string(), JsonValue::Bool(true)),
    ])
}

fn op_parse(id: &str, fmt: CsvFormat, case: &JsonValue) -> JsonValue {
    let input = case.get("input").and_then(|v| v.as_str()).unwrap_or("").to_string();

    let mut parser = match CsvParser::from_str(&input, fmt) {
        Ok(p) => p,
        Err(e) => return error_result(id, &e),
    };

    let records = match parser.get_records() {
        Ok(r) => r,
        Err(e) => return error_result(id, &e),
    };

    let header_comment = parser.get_header_comment().map(|s| s.to_string());
    let trailer_comment = parser.get_trailer_comment().map(|s| s.to_string());
    let header_names: Vec<String> = parser.get_header_names().to_vec();

    // header_names: null if no header configured
    // We emit null if the parser has no header map (no header was configured)
    let has_header = parser.get_header_map().is_some() || !header_names.is_empty();

    let json_records: Vec<JsonValue> = records.iter().map(|rec| {
        let values: Vec<JsonValue> = rec.values().iter().map(|v| {
            match v {
                Some(s) => JsonValue::Str(s.clone()),
                None => JsonValue::Null,
            }
        }).collect();
        let mut obj = vec![
            ("values".to_string(), JsonValue::Array(values)),
            ("recordNumber".to_string(), JsonValue::Number(rec.record_number() as f64)),
        ];
        if let Some(c) = rec.comment() {
            obj.push(("comment".to_string(), JsonValue::Str(c.to_string())));
        } else {
            obj.push(("comment".to_string(), JsonValue::Null));
        }
        JsonValue::Object(obj)
    }).collect();

    let mut obj = vec![
        ("id".to_string(), JsonValue::Str(id.to_string())),
        ("ok".to_string(), JsonValue::Bool(true)),
    ];

    // headerNames: array or null
    if has_header {
        obj.push(("headerNames".to_string(), JsonValue::Array(
            header_names.iter().map(|s| JsonValue::Str(s.clone())).collect()
        )));
    } else {
        obj.push(("headerNames".to_string(), JsonValue::Null));
    }

    obj.push(("headerComment".to_string(), match header_comment {
        Some(c) => JsonValue::Str(c),
        None => JsonValue::Null,
    }));
    obj.push(("trailerComment".to_string(), match trailer_comment {
        Some(c) => JsonValue::Str(c),
        None => JsonValue::Null,
    }));
    obj.push(("records".to_string(), JsonValue::Array(json_records)));

    JsonValue::Object(obj)
}

fn op_print(id: &str, fmt: CsvFormat, case: &JsonValue) -> JsonValue {
    let rows = match case.get("records").and_then(|v| v.as_array()) {
        Some(r) => r,
        None => &vec![],
    };

    let mut printer = match CsvPrinter::to_string_writer(fmt) {
        Ok(p) => p,
        Err(e) => return error_result(id, &e),
    };

    for row in rows {
        if let Some(fields) = row.as_array() {
            let opts: Vec<Option<&str>> = fields.iter().map(|v| {
                if v.is_null() { None } else { v.as_str() }
            }).collect();
            if let Err(e) = printer.print_record_opt(&opts) {
                return error_result(id, &e);
            }
        }
    }

    let output = printer.into_string();
    JsonValue::Object(vec![
        ("id".to_string(), JsonValue::Str(id.to_string())),
        ("ok".to_string(), JsonValue::Bool(true)),
        ("output".to_string(), JsonValue::Str(output)),
    ])
}

fn op_format(id: &str, fmt: CsvFormat, case: &JsonValue) -> JsonValue {
    let rows = case.get("records").and_then(|v| v.as_array());
    let first_row = rows.and_then(|r| r.first()).and_then(|r| r.as_array());

    let values: Vec<Option<String>> = match first_row {
        Some(fields) => fields.iter().map(|v| {
            if v.is_null() { None } else { v.as_str().map(|s| s.to_string()) }
        }).collect(),
        None => vec![],
    };

    let refs: Vec<Option<&str>> = values.iter().map(|v| v.as_deref()).collect();
    let output = fmt.format_opt(&refs);

    JsonValue::Object(vec![
        ("id".to_string(), JsonValue::Str(id.to_string())),
        ("ok".to_string(), JsonValue::Bool(true)),
        ("output".to_string(), JsonValue::Str(output)),
    ])
}

fn build_format(spec: Option<&JsonValue>) -> Result<CsvFormat, CsvError> {
    let base = match spec.and_then(|s| s.get("predefined")).and_then(|v| v.as_str()) {
        Some("RFC4180") | Some("rfc4180") => CsvFormat::rfc4180(),
        Some("EXCEL") | Some("excel") => CsvFormat::excel(),
        Some("TDF") | Some("tdf") => CsvFormat::tdf(),
        Some("MYSQL") | Some("mysql") => CsvFormat::mysql(),
        Some("ORACLE") | Some("oracle") => CsvFormat::oracle(),
        Some("POSTGRESQL_CSV") | Some("postgresql_csv") => CsvFormat::postgresql_csv(),
        Some("POSTGRESQL_TEXT") | Some("postgresql_text") => CsvFormat::postgresql_text(),
        Some("INFORMIX_UNLOAD") | Some("informix_unload") => CsvFormat::informix_unload(),
        Some("INFORMIX_UNLOAD_CSV") | Some("informix_unload_csv") => CsvFormat::informix_unload_csv(),
        Some("MONGODB_CSV") | Some("mongodb_csv") => CsvFormat::mongodb_csv(),
        Some("MONGODB_TSV") | Some("mongodb_tsv") => CsvFormat::mongodb_tsv(),
        _ => CsvFormat::default_format(),
    };

    let mut b = Builder::create_from(&base);

    if let Some(spec) = spec {
        // delimiter
        if let Some(d) = spec.get("delimiter").and_then(|v| v.as_str()) {
            b = b.set_delimiter(d);
        }
        // quote: present key with null = disable; present key with string = set
        if let Some(q_val) = spec.get("quote") {
            if q_val.is_null() {
                b = b.set_quote(None);
            } else if let Some(s) = q_val.as_str() {
                b = b.set_quote(s.chars().next());
            }
        }
        // escape
        if let Some(e_val) = spec.get("escape") {
            if e_val.is_null() {
                b = b.set_escape(None);
            } else if let Some(s) = e_val.as_str() {
                b = b.set_escape(s.chars().next());
            }
        }
        // commentMarker
        if let Some(c_val) = spec.get("commentMarker") {
            if c_val.is_null() {
                b = b.set_comment_marker(None);
            } else if let Some(s) = c_val.as_str() {
                b = b.set_comment_marker(s.chars().next());
            }
        }
        // recordSeparator
        if let Some(rs_val) = spec.get("recordSeparator") {
            if rs_val.is_null() {
                b = b.set_record_separator(None);
            } else if let Some(s) = rs_val.as_str() {
                b = b.set_record_separator(Some(s));
            }
        }
        // nullString
        if let Some(ns_val) = spec.get("nullString") {
            if ns_val.is_null() {
                b = b.set_null_string(None);
            } else if let Some(s) = ns_val.as_str() {
                b = b.set_null_string(Some(s));
            }
        }
        // quoteMode
        if let Some(qm_val) = spec.get("quoteMode") {
            if qm_val.is_null() {
                b = b.set_quote_mode(None);
            } else if let Some(s) = qm_val.as_str() {
                let qm = match s {
                    "ALL" => Some(QuoteMode::All),
                    "ALL_NON_NULL" => Some(QuoteMode::AllNonNull),
                    "MINIMAL" => Some(QuoteMode::Minimal),
                    "NON_NUMERIC" => Some(QuoteMode::NonNumeric),
                    "NONE" => Some(QuoteMode::None_),
                    _ => None,
                };
                b = b.set_quote_mode(qm);
            }
        }
        // duplicateHeaderMode
        if let Some(dhm_val) = spec.get("duplicateHeaderMode").and_then(|v| v.as_str()) {
            let dhm = match dhm_val {
                "ALLOW_ALL" => DuplicateHeaderMode::AllowAll,
                "ALLOW_EMPTY" => DuplicateHeaderMode::AllowEmpty,
                "DISALLOW" => DuplicateHeaderMode::Disallow,
                _ => DuplicateHeaderMode::AllowAll,
            };
            b = b.set_duplicate_header_mode(dhm);
        }
        // header
        if let Some(h_val) = spec.get("header") {
            if h_val.is_null() {
                b = b.set_headers(None);
            } else if let Some(arr) = h_val.as_array() {
                let hdrs: Vec<Option<String>> = arr.iter().map(|v| {
                    if v.is_null() { None } else { v.as_str().map(|s| s.to_string()) }
                }).collect();
                b = b.set_headers(Some(hdrs));
            }
        }
        // headerComments
        if let Some(hc_val) = spec.get("headerComments").and_then(|v| v.as_array()) {
            let hc: Vec<String> = hc_val.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
            b = b.set_header_comments(Some(hc));
        }
        // booleans
        if let Some(v) = spec.get("skipHeaderRecord").and_then(|v| v.as_bool()) {
            b = b.set_skip_header_record(v);
        }
        if let Some(v) = spec.get("ignoreEmptyLines").and_then(|v| v.as_bool()) {
            b = b.set_ignore_empty_lines(v);
        }
        if let Some(v) = spec.get("ignoreSurroundingSpaces").and_then(|v| v.as_bool()) {
            b = b.set_ignore_surrounding_spaces(v);
        }
        if let Some(v) = spec.get("trim").and_then(|v| v.as_bool()) {
            b = b.set_trim(v);
        }
        if let Some(v) = spec.get("trailingDelimiter").and_then(|v| v.as_bool()) {
            b = b.set_trailing_delimiter(v);
        }
        if let Some(v) = spec.get("allowMissingColumnNames").and_then(|v| v.as_bool()) {
            b = b.set_allow_missing_column_names(v);
        }
        if let Some(v) = spec.get("ignoreHeaderCase").and_then(|v| v.as_bool()) {
            b = b.set_ignore_header_case(v);
        }
        if let Some(v) = spec.get("lenientEof").and_then(|v| v.as_bool()) {
            b = b.set_lenient_eof(v);
        }
        if let Some(v) = spec.get("trailingData").and_then(|v| v.as_bool()) {
            b = b.set_trailing_data(v);
        }
        if let Some(v) = spec.get("maxRows").and_then(|v| v.as_i64()) {
            b = b.set_max_rows(v);
        }
    }

    b.build()
}
