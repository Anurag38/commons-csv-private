use std::io::{self, BufRead, Write};
use serde_json::{Value, json};
use commons_csv::{
    CsvFormat, CsvFormatBuilder, CsvParser, CsvPrinter, QuoteMode, DuplicateHeaderMode,
    Token, TokenType,
};
use commons_csv::lexer::Lexer;

fn predefined_format(name: &str) -> Option<CsvFormat> {
    match name {
        "DEFAULT" => Some(CsvFormat::default_format()),
        "EXCEL" => Some(CsvFormat::excel()),
        "INFORMIX_UNLOAD" => Some(CsvFormat::informix_unload()),
        "INFORMIX_UNLOAD_CSV" => Some(CsvFormat::informix_unload_csv()),
        "MONGODB_CSV" => Some(CsvFormat::mongodb_csv()),
        "MONGODB_TSV" => Some(CsvFormat::mongodb_tsv()),
        "MYSQL" => Some(CsvFormat::mysql()),
        "ORACLE" => Some(CsvFormat::oracle()),
        "POSTGRESQL_CSV" => Some(CsvFormat::postgresql_csv()),
        "POSTGRESQL_TEXT" => Some(CsvFormat::postgresql_text()),
        "RFC4180" => Some(CsvFormat::rfc4180()),
        "TDF" => Some(CsvFormat::tdf()),
        _ => None,
    }
}

fn build_format(fmt_val: &Value) -> Result<CsvFormat, String> {
    // Start with predefined or default, get builder
    let base: CsvFormat = if let Some(predefined) = fmt_val.get("predefined").and_then(|v| v.as_str()) {
        predefined_format(predefined)
            .ok_or_else(|| format!("Unknown predefined format: {}", predefined))?
    } else {
        CsvFormat::default_format()
    };

    let mut builder: CsvFormatBuilder = base.builder();

    // Override with explicit fields
    if let Some(v) = fmt_val.get("delimiter").and_then(|v| v.as_str()) {
        builder = builder.set_delimiter(v);
    }
    if let Some(v) = fmt_val.get("quote") {
        if v.is_null() {
            builder = builder.set_quote(None);
        } else if let Some(s) = v.as_str() {
            let c = s.chars().next().ok_or("quote must be 1-char string")?;
            builder = builder.set_quote(Some(c));
        }
    }
    if let Some(v) = fmt_val.get("escape") {
        if v.is_null() {
            builder = builder.set_escape(None);
        } else if let Some(s) = v.as_str() {
            let c = s.chars().next().ok_or("escape must be 1-char string")?;
            builder = builder.set_escape(Some(c));
        }
    }
    if let Some(v) = fmt_val.get("recordSeparator").and_then(|v| v.as_str()) {
        builder = builder.set_record_separator(v);
    }
    if let Some(v) = fmt_val.get("nullString") {
        if v.is_null() {
            builder = builder.set_null_string(None::<String>);
        } else if let Some(s) = v.as_str() {
            builder = builder.set_null_string(Some(s));
        }
    }
    if let Some(v) = fmt_val.get("quoteMode").and_then(|v| v.as_str()) {
        let qm = match v {
            "ALL" => QuoteMode::All,
            "ALL_NON_NULL" => QuoteMode::AllNonNull,
            "MINIMAL" => QuoteMode::Minimal,
            "NON_NUMERIC" => QuoteMode::NonNumeric,
            "NONE" => QuoteMode::None,
            _ => return Err(format!("Unknown quoteMode: {}", v)),
        };
        builder = builder.set_quote_mode(Some(qm));
    }
    if let Some(v) = fmt_val.get("commentMarker") {
        if v.is_null() {
            builder = builder.set_comment_marker(None);
        } else if let Some(s) = v.as_str() {
            let c = s.chars().next().ok_or("commentMarker must be 1-char string")?;
            builder = builder.set_comment_marker(Some(c));
        }
    }
    if let Some(v) = fmt_val.get("ignoreEmptyLines").and_then(|v| v.as_bool()) {
        builder = builder.set_ignore_empty_lines(v);
    }
    if let Some(v) = fmt_val.get("ignoreSurroundingSpaces").and_then(|v| v.as_bool()) {
        builder = builder.set_ignore_surrounding_spaces(v);
    }
    if let Some(v) = fmt_val.get("trim").and_then(|v| v.as_bool()) {
        builder = builder.set_trim(v);
    }
    if let Some(v) = fmt_val.get("trailingDelimiter").and_then(|v| v.as_bool()) {
        builder = builder.set_trailing_delimiter(v);
    }
    if let Some(v) = fmt_val.get("skipHeaderRecord").and_then(|v| v.as_bool()) {
        builder = builder.set_skip_header_record(v);
    }
    if let Some(v) = fmt_val.get("header") {
        if v.is_null() {
            builder = builder.set_header(None);
        } else if let Some(arr) = v.as_array() {
            let headers: Vec<String> = arr.iter()
                .map(|h| h.as_str().unwrap_or("").to_string())
                .collect();
            builder = builder.set_header(Some(headers));
        }
    }
    if let Some(v) = fmt_val.get("duplicateHeaderMode").and_then(|v| v.as_str()) {
        let dhm = match v {
            "ALLOW_ALL" => DuplicateHeaderMode::AllowAll,
            "ALLOW_EMPTY" => DuplicateHeaderMode::AllowEmpty,
            "DISALLOW" => DuplicateHeaderMode::Disallow,
            _ => return Err(format!("Unknown duplicateHeaderMode: {}", v)),
        };
        builder = builder.set_duplicate_header_mode(dhm);
    }
    if let Some(v) = fmt_val.get("allowMissingColumnNames").and_then(|v| v.as_bool()) {
        builder = builder.set_allow_missing_column_names(v);
    }
    if let Some(v) = fmt_val.get("autoFlush").and_then(|v| v.as_bool()) {
        builder = builder.set_auto_flush(v);
    }
    if let Some(v) = fmt_val.get("lenientEof").and_then(|v| v.as_bool()) {
        builder = builder.set_lenient_eof(v);
    }
    if let Some(v) = fmt_val.get("trailingData").and_then(|v| v.as_bool()) {
        builder = builder.set_trailing_data(v);
    }

    builder.build().map_err(|e| format!("{:?}", e))
}

fn op_parse(req: &Value) -> Value {
    let fmt_val = req.get("format").cloned().unwrap_or(Value::Object(Default::default()));
    let input = match req.get("input").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return json!({"error": "missing 'input' field"}),
    };

    let fmt = match build_format(&fmt_val) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };

    let cursor = std::io::Cursor::new(input.as_bytes().to_vec());
    let mut parser = match CsvParser::new(cursor, fmt) {
        Ok(p) => p,
        Err(e) => return json!({"error": format!("{:?}", e)}),
    };

    let mut records: Vec<Value> = Vec::with_capacity(16);
    loop {
        match parser.next_record() {
            Ok(Some(rec)) => {
                let values: Vec<Value> = rec.values().iter()
                    .map(|v| match v {
                        Some(s) => Value::String(s.clone()),
                        None => Value::Null,
                    })
                    .collect();
                records.push(Value::Array(values));
            }
            Ok(None) => break,
            Err(e) => return json!({"error": format!("{:?}", e)}),
        }
    }

    let header_names = parser.get_header_names();
    let headers: Value = if header_names.is_empty() {
        Value::Null
    } else {
        Value::Array(
            header_names.iter()
                .map(|s| Value::String(s.clone()))
                .collect()
        )
    };

    json!({"ok": true, "records": records, "headers": headers})
}

fn op_format_record(req: &Value) -> Value {
    let fmt_val = req.get("format").cloned().unwrap_or(Value::Object(Default::default()));
    let values_arr = match req.get("values").and_then(|v| v.as_array()) {
        Some(a) => a,
        None => return json!({"error": "missing 'values' field"}),
    };

    let fmt = match build_format(&fmt_val) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };

    let values: Vec<Option<&str>> = values_arr.iter()
        .map(|v| if v.is_null() { None } else { v.as_str() })
        .collect();

    match fmt.format_record(&values) {
        Ok(output) => json!({"output": output}),
        Err(e) => json!({"error": format!("{:?}", e)}),
    }
}

fn op_print(req: &Value) -> Value {
    let fmt_val = req.get("format").cloned().unwrap_or(Value::Object(Default::default()));
    let records_arr = match req.get("records").and_then(|v| v.as_array()) {
        Some(a) => a,
        None => return json!({"error": "missing 'records' field"}),
    };

    let fmt = match build_format(&fmt_val) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };

    let buf: Vec<u8> = Vec::with_capacity(256);
    let mut printer = match CsvPrinter::new(buf, fmt) {
        Ok(p) => p,
        Err(e) => return json!({"error": format!("{:?}", e)}),
    };

    for rec_val in records_arr {
        let rec = match rec_val.as_array() {
            Some(a) => a,
            None => return json!({"error": "each record must be an array"}),
        };
        let values: Vec<Option<&str>> = rec.iter()
            .map(|v| if v.is_null() { None } else { v.as_str() })
            .collect();
        if let Err(e) = printer.print_record(&values) {
            return json!({"error": format!("{:?}", e)});
        }
    }

    let bytes = printer.get_out().to_vec();
    match String::from_utf8(bytes) {
        Ok(s) => json!({"output": s}),
        Err(e) => json!({"error": format!("utf8 error: {}", e)}),
    }
}

fn op_tokens(req: &Value) -> Value {
    let fmt_val = req.get("format").cloned().unwrap_or(Value::Object(Default::default()));
    let input = match req.get("input").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return json!({"error": "missing 'input' field"}),
    };

    let fmt = match build_format(&fmt_val) {
        Ok(f) => f,
        Err(e) => return json!({"error": e}),
    };

    let cursor = std::io::Cursor::new(input.as_bytes().to_vec());
    let mut lexer = Lexer::new(&fmt, cursor);
    let mut token = Token::new();
    let mut tokens: Vec<Value> = Vec::with_capacity(32);

    loop {
        match lexer.next_token(&mut token) {
            Ok(t) => {
                let type_str = match t.type_ {
                    TokenType::Token => "TOKEN",
                    TokenType::Eof => "EOF",
                    TokenType::EoRecord => "EORECORD",
                    TokenType::Comment => "COMMENT",
                    TokenType::Invalid => "INVALID",
                };
                tokens.push(json!({
                    "type": type_str,
                    "content": t.content.clone(),
                    "isQuoted": t.is_quoted,
                }));
                if t.type_ == TokenType::Eof {
                    break;
                }
            }
            Err(e) => return json!({"error": format!("{:?}", e)}),
        }
        token.reset();
    }

    json!({"tokens": tokens})
}

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                let resp = json!({"error": format!("io error: {}", e)});
                let _ = writeln!(out, "{}", resp);
                return;
            }
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let resp = json!({"error": format!("json parse error: {}", e)});
                let _ = writeln!(out, "{}", resp);
                return;
            }
        };

        let op = req.get("op").and_then(|v| v.as_str()).unwrap_or("");
        let resp = match op {
            "parse" => op_parse(&req),
            "format_record" => op_format_record(&req),
            "print" => op_print(&req),
            "tokens" => op_tokens(&req),
            _ => json!({"error": format!("unknown op: {}", op)}),
        };

        let _ = writeln!(out, "{}", resp);
        return; // one request per run
    }
}
