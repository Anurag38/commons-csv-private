use std::collections::HashMap;
use std::io::{self, Read, Write};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use commons_csv::{CSVFormat, QuoteMode};

/// Format configuration from the JSON job.
#[derive(Debug, Deserialize, Default)]
struct FormatSpec {
    preset: Option<String>,
    delimiter: Option<String>,
    quote: Option<Value>,       // string or null
    escape: Option<Value>,      // string or null
    #[serde(rename = "commentMarker")]
    comment_marker: Option<Value>,
    #[serde(rename = "recordSeparator")]
    record_separator: Option<String>,
    #[serde(rename = "nullString")]
    null_string: Option<Value>,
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

    if let Some(q) = &spec.quote {
        if q.is_null() {
            fmt = fmt.with_quote_opt(None);
        } else if let Some(c) = parse_char(q) {
            fmt = fmt.with_quote(c);
        }
    }

    if let Some(e) = &spec.escape {
        if e.is_null() {
            fmt = fmt.with_escape_opt(None);
        } else if let Some(c) = parse_char(e) {
            fmt = fmt.with_escape(c);
        }
    }

    if let Some(cm) = &spec.comment_marker {
        if cm.is_null() {
            fmt = fmt.with_comment_marker_opt(None);
        } else if let Some(c) = parse_char(cm) {
            fmt = fmt.with_comment_marker(c);
        }
    }

    if let Some(rs) = &spec.record_separator {
        fmt = fmt.with_record_separator_str(rs);
    }

    if let Some(ns) = &spec.null_string {
        if ns.is_null() {
            fmt = fmt.with_null_string_opt(None);
        } else if let Some(s) = ns.as_str() {
            fmt = fmt.with_null_string(s);
        }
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

fn value_to_opt_str(v: &Value) -> Option<&str> {
    if v.is_null() { None } else { v.as_str() }
}

fn handle_parse(fmt: CSVFormat, input: String) -> Value {
    // stub — deeper behavior unimplemented
    unimplemented!("parse op not yet implemented")
}

fn handle_print(fmt: CSVFormat, rows: Vec<Vec<Value>>) -> Value {
    unimplemented!("print op not yet implemented")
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
    unimplemented!("format op not yet implemented")
}

fn handle_record(fmt: CSVFormat, input: String, query: Value) -> Value {
    unimplemented!("record op not yet implemented")
}

fn handle_perf(fmt: CSVFormat, input: String, iterations: usize) -> Value {
    unimplemented!("perf op not yet implemented")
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
