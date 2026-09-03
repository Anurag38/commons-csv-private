use commons_csv::{CSVFormat, CSVParser, CSVPrinter, CsvError, Predefined, QuoteMode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::env;
use std::io::Cursor;

/// Case schema from PROTOCOL.md
#[derive(Deserialize)]
struct Case {
    #[serde(default)]
    mode: String,
    format: FormatSpec,
    #[serde(default)]
    input: Option<String>,
    #[serde(rename = "input_path", default)]
    input_path: Option<String>,
    #[serde(default)]
    rows: Option<Vec<Vec<Option<String>>>>,
    #[serde(rename = "printComment", default)]
    print_comment: Option<String>,
    #[serde(default)]
    id: Option<String>,
}

#[derive(Deserialize)]
struct FormatSpec {
    predefined: Option<String>,
    delimiter: Option<String>,
    quote: Option<Value>,
    escape: Option<Value>,
    #[serde(rename = "commentMarker")]
    comment_marker: Option<Value>,
    #[serde(rename = "recordSeparator")]
    record_separator: Option<Value>,
    #[serde(rename = "nullString")]
    null_string: Option<Value>,
    header: Option<Value>,
    #[serde(rename = "headerComments")]
    header_comments: Option<Value>,
    #[serde(rename = "skipHeaderRecord", default)]
    skip_header_record: bool,
    #[serde(rename = "firstRecordAsHeader", default)]
    first_record_as_header: bool,
    #[serde(rename = "ignoreHeaderCase", default)]
    ignore_header_case: bool,
    #[serde(rename = "allowMissingColumnNames", default)]
    allow_missing_column_names: bool,
    #[serde(rename = "ignoreEmptyLines", default)]
    ignore_empty_lines: Option<bool>,
    #[serde(rename = "ignoreSurroundingSpaces", default)]
    ignore_surrounding_spaces: bool,
    #[serde(default)]
    trim: bool,
    #[serde(rename = "trailingDelimiter", default)]
    trailing_delimiter: bool,
    #[serde(rename = "autoFlush", default)]
    auto_flush: bool,
    #[serde(rename = "quoteMode")]
    quote_mode: Option<String>,
}

const NONE_SENTINEL: &str = "__NONE__";

fn parse_char_field(val: &Value) -> Result<Option<Option<char>>, CsvError> {
    // Returns:
    //   None => field is JSON null => leave base format
    //   Some(None) => __NONE__ sentinel => disable (pass None to with_*)
    //   Some(Some(c)) => use this char
    match val {
        Value::Null => Ok(None),
        Value::String(s) if s == NONE_SENTINEL => Ok(Some(None)),
        Value::String(s) => {
            let mut chars = s.chars();
            let c = chars.next().ok_or_else(|| CsvError::IllegalArgument("empty char".into()))?;
            Ok(Some(Some(c)))
        }
        _ => Err(CsvError::IllegalArgument(format!("unexpected char value: {}", val))),
    }
}

fn build_format(spec: &FormatSpec) -> Result<CSVFormat, CsvError> {
    // Start from predefined or default
    let mut fmt = if let Some(pred_name) = &spec.predefined {
        let pred = match pred_name.as_str() {
            "Default" => Predefined::Default,
            "Excel" => Predefined::Excel,
            "InformixUnload" => Predefined::InformixUnload,
            "InformixUnloadCsv" => Predefined::InformixUnloadCsv,
            "MySQL" => Predefined::MySql,
            "PostgreSQLCsv" => Predefined::PostgreSqlCsv,
            "PostgreSQLText" => Predefined::PostgreSqlText,
            "RFC4180" => Predefined::Rfc4180,
            "TDF" => Predefined::Tdf,
            other => return Err(CsvError::IllegalArgument(format!("unknown predefined: {}", other))),
        };
        pred.get_format()
    } else {
        // If delimiter provided, use new_format(delimiter); else DEFAULT
        if let Some(d) = &spec.delimiter {
            let c = d.chars().next().ok_or_else(|| CsvError::IllegalArgument("empty delimiter".into()))?;
            CSVFormat::new_format(c)?
        } else {
            CSVFormat::default_format()
        }
    };

    // Apply delimiter override (only if predefined was set and delimiter is also set)
    if spec.predefined.is_some() {
        if let Some(d) = &spec.delimiter {
            let c = d.chars().next().ok_or_else(|| CsvError::IllegalArgument("empty delimiter".into()))?;
            fmt = fmt.with_delimiter(c)?;
        }
    }

    // quote
    if let Some(q) = &spec.quote {
        match parse_char_field(q)? {
            Some(val) => fmt = fmt.with_quote(val)?,
            None => {} // leave base
        }
    }

    // escape
    if let Some(e) = &spec.escape {
        match parse_char_field(e)? {
            Some(val) => fmt = fmt.with_escape(val)?,
            None => {}
        }
    }

    // commentMarker
    if let Some(cm) = &spec.comment_marker {
        match parse_char_field(cm)? {
            Some(val) => fmt = fmt.with_comment_marker(val)?,
            None => {}
        }
    }

    // recordSeparator
    if let Some(rs) = &spec.record_separator {
        match rs {
            Value::Null => {} // leave base
            Value::String(s) if s == NONE_SENTINEL => fmt = fmt.with_record_separator(None),
            Value::String(s) => fmt = fmt.with_record_separator_str(s.clone()),
            _ => return Err(CsvError::IllegalArgument("bad recordSeparator".into())),
        }
    }

    // nullString
    if let Some(ns) = &spec.null_string {
        match ns {
            Value::Null => {} // leave base
            Value::String(s) if s == NONE_SENTINEL => fmt = fmt.with_null_string(None),
            Value::String(s) => fmt = fmt.with_null_string(Some(s.clone())),
            _ => return Err(CsvError::IllegalArgument("bad nullString".into())),
        }
    }

    // header
    if let Some(h) = &spec.header {
        match h {
            Value::Null => {} // leave base
            Value::Array(arr) if arr.is_empty() => {
                // empty array => auto-detect header (firstRecordAsHeader style)
                fmt = fmt.with_header(Some(vec![]))?;
            }
            Value::Array(arr) => {
                let headers: Vec<String> = arr.iter()
                    .map(|v| v.as_str().unwrap_or("").to_string())
                    .collect();
                fmt = fmt.with_header(Some(headers))?;
            }
            _ => return Err(CsvError::IllegalArgument("bad header".into())),
        }
    }

    // headerComments
    if let Some(hc) = &spec.header_comments {
        match hc {
            Value::Null => {} // leave base
            Value::Array(arr) => {
                let comments: Vec<String> = arr.iter()
                    .map(|v| v.as_str().unwrap_or("").to_string())
                    .collect();
                fmt = fmt.with_header_comments(Some(comments));
            }
            _ => return Err(CsvError::IllegalArgument("bad headerComments".into())),
        }
    }

    // boolean flags
    fmt = fmt.with_skip_header_record(spec.skip_header_record);
    fmt = fmt.with_ignore_header_case(spec.ignore_header_case);
    fmt = fmt.with_allow_missing_column_names(spec.allow_missing_column_names);
    fmt = fmt.with_ignore_surrounding_spaces(spec.ignore_surrounding_spaces);
    fmt = fmt.with_trim(spec.trim);
    fmt = fmt.with_trailing_delimiter(spec.trailing_delimiter);
    fmt = fmt.with_auto_flush(spec.auto_flush);

    if let Some(ie) = spec.ignore_empty_lines {
        fmt = fmt.with_ignore_empty_lines(ie);
    }

    if spec.first_record_as_header {
        fmt = fmt.with_first_record_as_header();
    }

    // quoteMode
    if let Some(qm) = &spec.quote_mode {
        let mode = match qm.as_str() {
            "ALL" => QuoteMode::All,
            "ALL_NON_NULL" => QuoteMode::AllNonNull,
            "MINIMAL" => QuoteMode::Minimal,
            "NON_NUMERIC" => QuoteMode::NonNumeric,
            "NONE" => QuoteMode::None,
            other => return Err(CsvError::IllegalArgument(format!("unknown quoteMode: {}", other))),
        };
        fmt = fmt.with_quote_mode(Some(mode))?;
    }

    fmt.validate()?;
    Ok(fmt)
}

fn run_parse(input: &str, format: CSVFormat) -> Result<Value, CsvError> {
    let mut parser = CSVParser::parse_str(input, format)?;
    let records = parser.get_records()?;
    let first_eol = parser.first_end_of_line().map(|s| s.to_string());
    let current_line = parser.current_line_number();
    let header_map: Option<HashMap<String, usize>> = parser.header_map().map(|m| m.clone());

    let rec_arr: Vec<Value> = records.iter().map(|r| {
        let values: Vec<Value> = r.values().iter().map(|v| {
            match v {
                Some(s) => Value::String(s.clone()),
                None => Value::Null,
            }
        }).collect();
        json!({
            "values": values,
            "comment": r.comment(),
            "recordNumber": r.record_number(),
            "characterPosition": r.character_position()
        })
    }).collect();

    let hm_val = match header_map {
        Some(m) => {
            let obj: serde_json::Map<String, Value> = m.into_iter()
                .map(|(k, v)| (k, json!(v)))
                .collect();
            Value::Object(obj)
        }
        None => Value::Null,
    };

    Ok(json!({
        "records": rec_arr,
        "headerMap": hm_val,
        "currentLineNumber": current_line,
        "firstEndOfLine": first_eol
    }))
}

fn run_print(rows: &[Vec<Option<String>>], print_comment: Option<&str>, format: CSVFormat) -> Result<Value, CsvError> {
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut printer = CSVPrinter::new(Cursor::new(&mut buf), format)?;
        if let Some(comment) = print_comment {
            printer.print_comment(comment)?;
        }
        for row in rows {
            let opts: Vec<Option<&str>> = row.iter().map(|v| v.as_deref()).collect();
            printer.print_record_opt(opts.iter().copied())?;
        }
        printer.close()?;
    }
    let output = String::from_utf8_lossy(&buf).into_owned();
    Ok(json!({ "output": output }))
}

fn run_parse_file(path: &str, format: CSVFormat) -> Result<Value, CsvError> {
    let mut parser = CSVParser::parse_file(path, format)?;
    let records = parser.get_records()?;
    Ok(json!({
        "recordCount": records.len(),
        "currentLineNumber": parser.current_line_number()
    }))
}

fn main() {
    let args: Vec<String> = env::args().collect();

    let result = run(&args);
    match result {
        Ok(v) => println!("{}", v),
        Err(e) => {
            let token = e.java_exception_name();
            println!("{{\"error\":\"{}\"}}", token);
        }
    }
}

fn run(args: &[String]) -> Result<Value, CsvError> {
    if args.len() < 2 {
        return Err(CsvError::IllegalArgument("usage: csv-dump <case.json> | csv-dump parse-file <path> <case.json>".into()));
    }

    // Special mode: csv-dump parse-file <input_path> <case.json>
    if args[1] == "parse-file" {
        if args.len() < 4 {
            return Err(CsvError::IllegalArgument("usage: csv-dump parse-file <input_path> <case.json>".into()));
        }
        let input_path = &args[2];
        let case_path = &args[3];
        let case_str = std::fs::read_to_string(case_path)
            .map_err(|e| CsvError::Io(e))?;
        let case: Case = serde_json::from_str(&case_str)
            .map_err(|e| CsvError::IllegalArgument(format!("bad case JSON: {}", e)))?;
        let format = build_format(&case.format)?;
        return run_parse_file(input_path, format);
    }

    let case_path = &args[1];
    let case_str = std::fs::read_to_string(case_path)
        .map_err(|e| CsvError::Io(e))?;
    let case: Case = serde_json::from_str(&case_str)
        .map_err(|e| CsvError::IllegalArgument(format!("bad case JSON: {}", e)))?;

    let format = build_format(&case.format)?;

    match case.mode.as_str() {
        "parse" => {
            let input = case.input.as_deref().unwrap_or("");
            run_parse(input, format)
        }
        "print" => {
            let rows = case.rows.as_deref().unwrap_or(&[]);
            run_print(rows, case.print_comment.as_deref(), format)
        }
        "parse-file" => {
            // mode field says "parse-file", input_path in case.input_path or case.input
            let input_path = case.input_path.as_deref()
                .or(case.input.as_deref())
                .ok_or_else(|| CsvError::IllegalArgument("parse-file mode requires input_path".into()))?;
            run_parse_file(input_path, format)
        }
        other => Err(CsvError::IllegalArgument(format!("unknown mode: {}", other))),
    }
}
