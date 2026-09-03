/// Differential-oracle probe binary.
/// Reads one JSON request from stdin, writes one JSON response to stdout.
/// Protocol defined in conventions.md.
use commons_csv::{CSVFormat, CSVPrinter, QuoteMode};
use commons_csv::format::Predefined;

fn main() {
    let mut input = String::new();
    std::io::stdin().read_line(&mut input).expect("read stdin");
    // Try reading more (handle multi-line JSON)
    // Read all of stdin
    let mut rest = String::new();
    use std::io::Read;
    std::io::stdin().read_to_string(&mut rest).ok();
    let input = input + &rest;

    match handle_request(&input.trim()) {
        Ok(out) => print!("{}", out),
        Err(e) => print!("{{\"error\":{}}}", json_string(&e)),
    }
}

fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn handle_request(input: &str) -> Result<String, String> {
    let val: serde_json::Value = serde_json::from_str(input)
        .map_err(|e| format!("JSON parse error: {}", e))?;

    let op = val["op"].as_str().unwrap_or("");
    let fmt_val = &val["format"];

    match op {
        "print" => {
            let fmt = build_format(fmt_val)?;
            let records = &val["records"];
            let mut printer = CSVPrinter::new(fmt)
                .map_err(|e| e.to_string())?;

            if let Some(arr) = records.as_array() {
                for rec in arr {
                    if let Some(fields) = rec.as_array() {
                        let vals: Vec<Option<String>> = fields.iter().map(|v| {
                            if v.is_null() { None } else { v.as_str().map(|s| s.to_string()) }
                        }).collect();
                        let refs: Vec<Option<&str>> = vals.iter().map(|v| v.as_deref()).collect();
                        printer.print_record(&refs).map_err(|e| e.to_string())?;
                    }
                }
            }

            let output = printer.get_out().to_string();
            Ok(format!("{{\"output\":{}}}", json_string(&output)))
        }
        "format" => {
            let fmt = build_format(fmt_val)?;
            let records = &val["records"];
            let values: Vec<Option<&str>> = if let Some(arr) = records.as_array() {
                if let Some(first) = arr.first() {
                    if let Some(fields) = first.as_array() {
                        fields.iter().map(|v| {
                            if v.is_null() { None } else { v.as_str() }
                        }).collect()
                    } else {
                        vec![]
                    }
                } else {
                    vec![]
                }
            } else {
                vec![]
            };
            let result = fmt.format(&values);
            Ok(format!("{{\"output\":{}}}", json_string(&result)))
        }
        _ => Err(format!("unknown op: {}", op)),
    }
}

fn build_format(v: &serde_json::Value) -> Result<CSVFormat, String> {
    // Start from predefined if present
    let mut fmt = if let Some(pre) = v["predefined"].as_str() {
        Predefined::from_name(pre)
            .ok_or_else(|| format!("unknown predefined: {}", pre))?
            .get_format()
    } else {
        // Build from fields
        let delimiter = v["delimiter"].as_str()
            .and_then(|s| s.chars().next())
            .unwrap_or(',');
        CSVFormat::new_format(delimiter).map_err(|e| e.to_string())?
    };

    // Apply overrides from JSON fields (when predefined is set, overrides are applied on top)
    // delimiter
    if !v["predefined"].is_string() {
        // already set above
    } else if let Some(d) = v["delimiter"].as_str() {
        if let Some(c) = d.chars().next() {
            fmt = fmt.with_delimiter(c).map_err(|e| e.to_string())?;
        }
    }

    // quote
    if let Some(q) = v.get("quote") {
        if q.is_null() {
            fmt = fmt.with_quote_char(None).map_err(|e| e.to_string())?;
        } else if let Some(s) = q.as_str() {
            fmt = fmt.with_quote_char(s.chars().next()).map_err(|e| e.to_string())?;
        }
    }

    // quote_mode
    if let Some(qm) = v["quote_mode"].as_str() {
        let mode = match qm {
            "ALL" => QuoteMode::ALL,
            "ALL_NON_NULL" => QuoteMode::ALL_NON_NULL,
            "MINIMAL" => QuoteMode::MINIMAL,
            "NON_NUMERIC" => QuoteMode::NON_NUMERIC,
            "NONE" => QuoteMode::NONE,
            _ => return Err(format!("unknown quote_mode: {}", qm)),
        };
        fmt = fmt.with_quote_mode(Some(mode)).map_err(|e| e.to_string())?;
    }

    // escape
    if let Some(e) = v.get("escape") {
        if e.is_null() {
            fmt = fmt.with_escape_char(None).map_err(|e| e.to_string())?;
        } else if let Some(s) = e.as_str() {
            fmt = fmt.with_escape_char(s.chars().next()).map_err(|e| e.to_string())?;
        }
    }

    // comment
    if let Some(c) = v.get("comment") {
        if c.is_null() {
            fmt = fmt.with_comment_marker(None).map_err(|e| e.to_string())?;
        } else if let Some(s) = c.as_str() {
            fmt = fmt.with_comment_marker(s.chars().next()).map_err(|e| e.to_string())?;
        }
    }

    // record_separator
    if let Some(rs) = v["record_separator"].as_str() {
        fmt = fmt.with_record_separator_str(Some(rs.to_string())).map_err(|e| e.to_string())?;
    }

    // null_string
    if let Some(ns) = v.get("null_string") {
        if ns.is_null() {
            fmt = fmt.with_null_string(None).map_err(|e| e.to_string())?;
        } else if let Some(s) = ns.as_str() {
            fmt = fmt.with_null_string(Some(s.to_string())).map_err(|e| e.to_string())?;
        }
    }

    // trailing_delimiter
    if let Some(td) = v["trailing_delimiter"].as_bool() {
        fmt = fmt.with_trailing_delimiter(td).map_err(|e| e.to_string())?;
    }

    // trim
    if let Some(t) = v["trim"].as_bool() {
        fmt = fmt.with_trim(t).map_err(|e| e.to_string())?;
    }

    // header_comments
    if let Some(hc) = v.get("header_comments") {
        if hc.is_null() {
            fmt = fmt.with_header_comments(None).map_err(|e| e.to_string())?;
        } else if let Some(arr) = hc.as_array() {
            let comments: Vec<String> = arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            fmt = fmt.with_header_comments(Some(comments)).map_err(|e| e.to_string())?;
        }
    }

    // header
    if let Some(h) = v.get("header") {
        if h.is_null() {
            // no header
        } else if let Some(arr) = h.as_array() {
            let headers: Vec<String> = arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            fmt = fmt.with_header(Some(headers)).map_err(|e| e.to_string())?;
        }
    }

    // skip_header_record
    if let Some(shr) = v["skip_header_record"].as_bool() {
        fmt = fmt.with_skip_header_record(shr).map_err(|e| e.to_string())?;
    }

    // ignore_surrounding_spaces
    if let Some(iss) = v["ignore_surrounding_spaces"].as_bool() {
        fmt = fmt.with_ignore_surrounding_spaces(iss).map_err(|e| e.to_string())?;
    }

    // ignore_empty_lines
    if let Some(iel) = v["ignore_empty_lines"].as_bool() {
        fmt = fmt.with_ignore_empty_lines(iel).map_err(|e| e.to_string())?;
    }

    // ignore_header_case
    if let Some(ihc) = v["ignore_header_case"].as_bool() {
        fmt = fmt.with_ignore_header_case(ihc).map_err(|e| e.to_string())?;
    }

    // allow_missing_column_names
    if let Some(amcn) = v["allow_missing_column_names"].as_bool() {
        fmt = fmt.with_allow_missing_column_names(amcn).map_err(|e| e.to_string())?;
    }

    Ok(fmt)
}
