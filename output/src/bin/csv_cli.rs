use commons_csv::*;
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let input = input.trim();
    let results = process_input(input);
    println!("{}", results);
}

// Minimal JSON value type
#[derive(Debug, Clone)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    fn as_str(&self) -> Option<&str> {
        match self { JsonValue::Str(s) => Some(s), _ => None }
    }

    fn as_array(&self) -> Option<&Vec<JsonValue>> {
        match self { JsonValue::Array(a) => Some(a), _ => None }
    }

    fn as_object(&self) -> Option<&Vec<(String, JsonValue)>> {
        match self { JsonValue::Object(o) => Some(o), _ => None }
    }

    fn get(&self, key: &str) -> Option<&JsonValue> {
        self.as_object()?.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn as_bool(&self) -> Option<bool> {
        match self { JsonValue::Bool(b) => Some(*b), _ => None }
    }

    fn as_i64(&self) -> Option<i64> {
        match self { JsonValue::Number(n) => Some(*n as i64), _ => None }
    }
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn new(s: &str) -> Self {
        JsonParser { chars: s.chars().collect(), pos: 0 }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied();
        if c.is_some() { self.pos += 1; }
        c
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) { self.next(); }
    }

    fn parse_value(&mut self) -> JsonValue {
        self.skip_ws();
        match self.peek() {
            Some('"') => JsonValue::Str(self.parse_string()),
            Some('{') => self.parse_object(),
            Some('[') => self.parse_array(),
            Some('t') => { self.pos += 4; JsonValue::Bool(true) }
            Some('f') => { self.pos += 5; JsonValue::Bool(false) }
            Some('n') => { self.pos += 4; JsonValue::Null }
            Some(c) if c == '-' || c.is_ascii_digit() => self.parse_number(),
            _ => JsonValue::Null,
        }
    }

    fn parse_string(&mut self) -> String {
        self.next(); // consume "
        let mut s = String::new();
        loop {
            match self.next() {
                None | Some('"') => break,
                Some('\\') => match self.next() {
                    Some('"') => s.push('"'),
                    Some('\\') => s.push('\\'),
                    Some('/') => s.push('/'),
                    Some('n') => s.push('\n'),
                    Some('r') => s.push('\r'),
                    Some('t') => s.push('\t'),
                    Some('b') => s.push('\x08'),
                    Some('f') => s.push('\x0C'),
                    Some('u') => {
                        let mut hex = String::new();
                        for _ in 0..4 { if let Some(c) = self.next() { hex.push(c); } }
                        if let Ok(n) = u32::from_str_radix(&hex, 16) {
                            if let Some(c) = char::from_u32(n) { s.push(c); }
                        }
                    }
                    Some(c) => s.push(c),
                    None => break,
                },
                Some(c) => s.push(c),
            }
        }
        s
    }

    fn parse_object(&mut self) -> JsonValue {
        self.next(); // {
        let mut obj = Vec::new();
        self.skip_ws();
        if self.peek() == Some('}') { self.next(); return JsonValue::Object(obj); }
        loop {
            self.skip_ws();
            if self.peek() != Some('"') { break; }
            let key = self.parse_string();
            self.skip_ws();
            self.next(); // :
            let val = self.parse_value();
            obj.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(',') => { self.next(); }
                _ => break,
            }
        }
        self.skip_ws();
        if self.peek() == Some('}') { self.next(); }
        JsonValue::Object(obj)
    }

    fn parse_array(&mut self) -> JsonValue {
        self.next(); // [
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') { self.next(); return JsonValue::Array(arr); }
        loop {
            arr.push(self.parse_value());
            self.skip_ws();
            match self.peek() {
                Some(',') => { self.next(); }
                _ => break,
            }
        }
        self.skip_ws();
        if self.peek() == Some(']') { self.next(); }
        JsonValue::Array(arr)
    }

    fn parse_number(&mut self) -> JsonValue {
        let mut s = String::new();
        if self.peek() == Some('-') { s.push(self.next().unwrap()); }
        while matches!(self.peek(), Some('0'..='9' | '.' | 'e' | 'E' | '+' | '-')) {
            s.push(self.next().unwrap());
        }
        JsonValue::Number(s.parse::<f64>().unwrap_or(0.0))
    }
}

fn json_string(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 32 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn opt_str_to_json(v: Option<&str>) -> String {
    match v { None => "null".to_string(), Some(s) => json_string(s) }
}

fn opt_char_to_json(v: Option<char>) -> String {
    match v { None => "null".to_string(), Some(c) => json_string(&c.to_string()) }
}

fn err_json(e: &CsvError) -> String {
    format!("{{\"error\":{{\"kind\":{},\"type\":{}}}}}",
        json_string(e.kind()),
        json_string(match e {
            CsvError::Csv(_) => "CsvException",
            CsvError::IllegalArgument(_) => "IllegalArgumentException",
            CsvError::IllegalState(_) => "IllegalStateException",
            CsvError::Io(_) => "IOException",
        }))
}

/// Apply FormatSpec overrides onto a base CsvFormat.
/// PROTOCOL.md: format.base selects the base; remaining keys are overrides.
fn apply_format_spec(spec: &JsonValue) -> Result<CsvFormat, CsvError> {
    let base_name = spec.get("base").and_then(|v| v.as_str()).unwrap_or("DEFAULT");
    let base = CsvFormat::by_name(base_name)?;

    let mut b = CsvFormatBuilder::new();
    // Copy from base
    b = b.delimiter(base.delimiter_string().to_string());
    b = b.quote(base.quote_char());
    if let Some(qm) = base.quote_mode() { b = b.quote_mode(Some(qm.clone())); } else { b = b.quote_mode(None); }
    b = b.escape(base.escape_char());
    b = b.comment_marker(base.comment_marker());
    b = b.null_string(base.null_string().map(|s| s.to_string()));
    b = b.record_separator(base.record_separator().map(|s| s.to_string()));
    b = b.header(base.header().map(|h| h.clone()));
    b = b.skip_header_record(base.skip_header_record());
    b = b.ignore_empty_lines(base.ignore_empty_lines());
    b = b.ignore_surrounding_spaces(base.ignore_surrounding_spaces());
    b = b.trim(base.trim());
    b = b.trailing_delimiter(base.trailing_delimiter());
    b = b.allow_missing_column_names(base.allow_missing_column_names());
    b = b.ignore_header_case(base.ignore_header_case());
    b = b.duplicate_header_mode(base.duplicate_header_mode().clone());
    b = b.lenient_eof(base.lenient_eof());
    b = b.trailing_data(base.trailing_data());
    b = b.max_rows(base.max_rows());

    if let Some(obj) = spec.as_object() {
        for (key, val) in obj {
            match key.as_str() {
                "base" => {} // already handled
                "delimiter" => {
                    if let Some(s) = val.as_str() { b = b.delimiter(s.to_string()); }
                }
                "quote" => match val {
                    JsonValue::Null => b = b.quote(None),
                    JsonValue::Str(s) => b = b.quote(s.chars().next()),
                    _ => {}
                },
                "quoteMode" => match val {
                    JsonValue::Null => b = b.quote_mode(None),
                    JsonValue::Str(s) => {
                        let qm = QuoteMode::from_name(s)?;
                        b = b.quote_mode(Some(qm));
                    }
                    _ => {}
                },
                "escape" => match val {
                    JsonValue::Null => b = b.escape(None),
                    JsonValue::Str(s) => b = b.escape(s.chars().next()),
                    _ => {}
                },
                "commentMarker" => match val {
                    JsonValue::Null => b = b.comment_marker(None),
                    JsonValue::Str(s) => b = b.comment_marker(s.chars().next()),
                    _ => {}
                },
                "nullString" => match val {
                    JsonValue::Null => b = b.null_string(None),
                    JsonValue::Str(s) => b = b.null_string(Some(s.clone())),
                    _ => {}
                },
                "recordSeparator" => match val {
                    JsonValue::Null => b = b.record_separator(None),
                    JsonValue::Str(s) => b = b.record_separator(Some(s.clone())),
                    _ => {}
                },
                "header" => match val {
                    JsonValue::Null => b = b.header(None),
                    JsonValue::Array(arr) => {
                        let h: Vec<String> = arr.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect();
                        b = b.header(Some(h));
                    }
                    _ => {}
                },
                "skipHeaderRecord" => {
                    if let Some(v) = val.as_bool() { b = b.skip_header_record(v); }
                }
                "ignoreEmptyLines" => {
                    if let Some(v) = val.as_bool() { b = b.ignore_empty_lines(v); }
                }
                "ignoreSurroundingSpaces" => {
                    if let Some(v) = val.as_bool() { b = b.ignore_surrounding_spaces(v); }
                }
                "trim" => {
                    if let Some(v) = val.as_bool() { b = b.trim(v); }
                }
                "trailingDelimiter" => {
                    if let Some(v) = val.as_bool() { b = b.trailing_delimiter(v); }
                }
                "allowMissingColumnNames" => {
                    if let Some(v) = val.as_bool() { b = b.allow_missing_column_names(v); }
                }
                "ignoreHeaderCase" => {
                    if let Some(v) = val.as_bool() { b = b.ignore_header_case(v); }
                }
                "duplicateHeaderMode" => {
                    if let Some(s) = val.as_str() {
                        let dhm = DuplicateHeaderMode::from_name(s)?;
                        b = b.duplicate_header_mode(dhm);
                    }
                }
                "lenientEof" => {
                    if let Some(v) = val.as_bool() { b = b.lenient_eof(v); }
                }
                "trailingData" => {
                    if let Some(v) = val.as_bool() { b = b.trailing_data(v); }
                }
                "maxRows" => {
                    if let Some(v) = val.as_i64() { b = b.max_rows(v); }
                }
                _ => {}
            }
        }
    }
    b.build()
}

fn process_case(case: &JsonValue) -> String {
    let op = case.get("op").and_then(|v| v.as_str()).unwrap_or("parse");
    let format_spec = case.get("format").cloned().unwrap_or(JsonValue::Object(vec![]));

    let format = match apply_format_spec(&format_spec) {
        Ok(f) => f,
        Err(e) => return err_json(&e),
    };

    match op {
        "parse" => do_parse(case, &format),
        "print" => do_print(case, &format),
        "describe" => do_describe(&format),
        _ => format!("{{\"error\":{{\"kind\":\"illegal_argument\",\"type\":\"IllegalArgumentException\"}}}}"),
    }
}

fn do_parse(case: &JsonValue, format: &CsvFormat) -> String {
    let input = case.get("input").and_then(|v| v.as_str()).unwrap_or("");

    let mut parser = match parse_str(input, format) {
        Ok(p) => p,
        Err(e) => return err_json(&e),
    };

    let records = match parser.records() {
        Ok(r) => r,
        Err(e) => return err_json(&e),
    };

    let mut out = String::from("{\"records\":[");
    for (i, rec) in records.iter().enumerate() {
        if i > 0 { out.push(','); }
        out.push_str("{\"values\":[");
        for (j, v) in rec.values.iter().enumerate() {
            if j > 0 { out.push(','); }
            match v {
                None => out.push_str("null"),
                Some(s) => out.push_str(&json_string(s)),
            }
        }
        out.push_str("],\"recordNumber\":");
        out.push_str(&rec.record_number.to_string());
        out.push_str(",\"comment\":");
        match &rec.comment {
            None => out.push_str("null"),
            Some(s) => out.push_str(&json_string(s)),
        }
        out.push('}');
    }
    out.push(']');

    out.push_str(",\"headerNames\":");
    match parser.header_names() {
        None => out.push_str("null"),
        Some(names) => {
            out.push('[');
            for (i, n) in names.iter().enumerate() {
                if i > 0 { out.push(','); }
                out.push_str(&json_string(n));
            }
            out.push(']');
        }
    }

    out.push_str(",\"headerMap\":");
    match parser.header_map() {
        None => out.push_str("null"),
        Some(map) => {
            out.push('{');
            let mut first = true;
            for (k, v) in map.iter() {
                if !first { out.push(','); }
                first = false;
                out.push_str(&json_string(k));
                out.push(':');
                out.push_str(&v.to_string());
            }
            out.push('}');
        }
    }

    out.push_str(",\"firstEndOfLine\":");
    match parser.get_first_end_of_line() {
        None => out.push_str("null"),
        Some(s) => out.push_str(&json_string(&s)),
    }

    out.push_str(",\"error\":null}");
    out
}

fn do_print(case: &JsonValue, format: &CsvFormat) -> String {
    // PROTOCOL.md uses "records" for op=print
    let rows = case.get("records").and_then(|v| v.as_array()).cloned().unwrap_or_default();

    let mut output = String::new();
    let mut printer = match CsvPrinter::new(&mut output, format.clone()) {
        Ok(p) => p,
        Err(e) => return err_json(&e),
    };

    for row in &rows {
        if let Some(arr) = row.as_array() {
            let values: Vec<Option<&str>> = arr.iter().map(|v| match v {
                JsonValue::Null => None,
                JsonValue::Str(s) => Some(s.as_str()),
                _ => None,
            }).collect();
            if let Err(e) = printer.print_record(&values) {
                return err_json(&e);
            }
        }
    }

    drop(printer);
    format!("{{\"output\":{},\"error\":null}}", json_string(&output))
}

fn do_describe(format: &CsvFormat) -> String {
    let mut out = String::from("{");
    out.push_str(&format!("\"delimiterString\":{}", json_string(format.delimiter_string())));
    out.push_str(&format!(",\"quote\":{}", opt_char_to_json(format.quote_char())));
    out.push_str(&format!(",\"quoteMode\":{}", match format.quote_mode() {
        None => "null".to_string(),
        Some(qm) => json_string(qm.name()),
    }));
    out.push_str(&format!(",\"escape\":{}", opt_char_to_json(format.escape_char())));
    out.push_str(&format!(",\"commentMarker\":{}", opt_char_to_json(format.comment_marker())));
    out.push_str(&format!(",\"nullString\":{}", opt_str_to_json(format.null_string())));
    out.push_str(&format!(",\"recordSeparator\":{}", opt_str_to_json(format.record_separator())));
    out.push_str(&format!(",\"ignoreEmptyLines\":{}", format.ignore_empty_lines()));
    out.push_str(&format!(",\"ignoreSurroundingSpaces\":{}", format.ignore_surrounding_spaces()));
    out.push_str(&format!(",\"trim\":{}", format.trim()));
    out.push_str(&format!(",\"trailingDelimiter\":{}", format.trailing_delimiter()));
    out.push_str(&format!(",\"skipHeaderRecord\":{}", format.skip_header_record()));
    out.push_str(&format!(",\"allowMissingColumnNames\":{}", format.allow_missing_column_names()));
    out.push_str(&format!(",\"ignoreHeaderCase\":{}", format.ignore_header_case()));
    out.push_str(&format!(",\"duplicateHeaderMode\":{}", json_string(format.duplicate_header_mode().name())));
    out.push_str(&format!(",\"lenientEof\":{}", format.lenient_eof()));
    out.push_str(&format!(",\"trailingData\":{}", format.trailing_data()));
    out.push_str(&format!(",\"maxRows\":{}", format.max_rows()));
    out.push_str(",\"header\":");
    match format.header() {
        None => out.push_str("null"),
        Some(h) => {
            out.push('[');
            for (i, s) in h.iter().enumerate() {
                if i > 0 { out.push(','); }
                out.push_str(&json_string(s));
            }
            out.push(']');
        }
    }
    out.push_str(",\"error\":null}");
    out
}

fn process_input(input: &str) -> String {
    let mut p = JsonParser::new(input);
    let val = p.parse_value();

    let cases = match val.get("cases").and_then(|v| v.as_array()) {
        Some(c) => c.clone(),
        None => return "{\"results\":[]}".to_string(),
    };

    let mut results = String::from("{\"results\":[");
    for (i, case) in cases.iter().enumerate() {
        if i > 0 { results.push(','); }
        results.push_str(&process_case(case));
    }
    results.push_str("]}");
    results
}
