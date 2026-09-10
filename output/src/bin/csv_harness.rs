/// CSV differential harness — reads one JSON request from stdin, writes one JSON response to stdout.
/// Protocol: .parallel-agents/conventions.md
use commons_csv::{CSVFormat, CSVParser, CSVPrinter, CsvError, Predefined, QuoteMode};
use commons_csv::format::ValueKind;
use commons_csv::record::{CSVRecord, with_value_by_index, with_value_by_name, with_comment as with_comment_fn};
use serde_json::{Value as JVal};
use serde_json::map::Map as JMap;
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Instant;

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("read stdin");
    let req: JVal = serde_json::from_str(&input).expect("parse JSON request");

    let mode = req["mode"].as_str().unwrap_or("");
    let response = match mode {
        "parse"  => handle_parse(&req),
        "print"  => handle_print(&req),
        "format" => handle_format(&req),
        "mutate" => handle_mutate(&req),
        "perf"   => handle_perf(&req),
        _        => obj(vec![("error", jstr(format!("unknown mode: {}", mode)))]),
    };

    println!("{}", serde_json::to_string(&response).unwrap());
}

// ─── JSON helpers (preserve_order feature keeps insertion order) ───────────────

fn obj(pairs: Vec<(&str, JVal)>) -> JVal {
    let mut m = JMap::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    JVal::Object(m)
}

fn jstr(s: impl Into<String>) -> JVal {
    JVal::String(s.into())
}

fn jnull() -> JVal { JVal::Null }
fn jbool(b: bool) -> JVal { JVal::Bool(b) }

fn ji64(n: i64) -> JVal {
    JVal::Number(serde_json::Number::from(n))
}

fn jusize(n: usize) -> JVal {
    JVal::Number(serde_json::Number::from(n))
}

fn char_to_jval(c: Option<char>) -> JVal {
    match c { Some(ch) => jstr(ch.to_string()), None => jnull() }
}

fn str_opt_to_jval(s: Option<&str>) -> JVal {
    match s { Some(st) => jstr(st), None => jnull() }
}

/// Extract just the bare message from a CsvError (strip "IllegalArgumentException: " prefix).
fn bare_error(e: &CsvError) -> String {
    match e {
        CsvError::IllegalArgument { msg } => msg.clone(),
        CsvError::Io { msg }             => msg.clone(),
        CsvError::IllegalState { msg }   => msg.clone(),
    }
}

// ─── Format builder ───────────────────────────────────────────────────────────

fn build_format(req: &JVal) -> Result<CSVFormat, String> {
    let fmt_obj = &req["format"];

    let mut fmt = if let Some(p) = fmt_obj["predefined"].as_str() {
        let canonical = normalize_predefined(p);
        Predefined::from_str(&canonical)
            .ok_or_else(|| format!("Unknown predefined format: {}", p))?
            .get_format()
    } else {
        Predefined::Default.get_format()
    };

    if !fmt_obj["delimiter"].is_null() {
        if let Some(s) = fmt_obj["delimiter"].as_str() {
            let c = s.chars().next().ok_or("delimiter must be non-empty")?;
            fmt = fmt.with_delimiter(c);
        }
    }

    if fmt_obj.get("quote").is_some() {
        if fmt_obj["quote"].is_null() {
            fmt = fmt.with_quote(None);
        } else if let Some(s) = fmt_obj["quote"].as_str() {
            let c = s.chars().next().ok_or("quote must be a 1-char string or null")?;
            fmt = fmt.with_quote(Some(c));
        }
    }

    if fmt_obj.get("quote_mode").is_some() {
        if fmt_obj["quote_mode"].is_null() {
            fmt = fmt.with_quote_mode(None);
        } else if let Some(s) = fmt_obj["quote_mode"].as_str() {
            let qm = parse_quote_mode(s).ok_or_else(|| format!("Unknown quote_mode: {}", s))?;
            fmt = fmt.with_quote_mode(Some(qm));
        }
    }

    if fmt_obj.get("comment_marker").is_some() {
        if fmt_obj["comment_marker"].is_null() {
            fmt = fmt.with_comment_marker(None);
        } else if let Some(s) = fmt_obj["comment_marker"].as_str() {
            let c = s.chars().next().ok_or("comment_marker must be non-empty")?;
            fmt = fmt.with_comment_marker(Some(c));
        }
    }

    if fmt_obj.get("escape").is_some() {
        if fmt_obj["escape"].is_null() {
            fmt = fmt.with_escape(None);
        } else if let Some(s) = fmt_obj["escape"].as_str() {
            let c = s.chars().next().ok_or("escape must be non-empty")?;
            fmt = fmt.with_escape(Some(c));
        }
    }

    if let Some(b) = fmt_obj["ignore_surrounding_spaces"].as_bool() {
        fmt = fmt.with_ignore_surrounding_spaces(b);
    }
    if let Some(b) = fmt_obj["ignore_empty_lines"].as_bool() {
        fmt = fmt.with_ignore_empty_lines(b);
    }

    if fmt_obj.get("record_separator").is_some() {
        if fmt_obj["record_separator"].is_null() {
            fmt = fmt.with_record_separator(None);
        } else if let Some(s) = fmt_obj["record_separator"].as_str() {
            fmt = fmt.with_record_separator(Some(s));
        }
    }

    if fmt_obj.get("null_string").is_some() {
        if fmt_obj["null_string"].is_null() {
            fmt = fmt.with_null_string(None);
        } else if let Some(s) = fmt_obj["null_string"].as_str() {
            fmt = fmt.with_null_string(Some(s));
        }
    }

    if fmt_obj.get("header").is_some() {
        if fmt_obj["header"].is_null() {
            fmt = fmt.with_header(None);
        } else if let Some(arr) = fmt_obj["header"].as_array() {
            let header: Vec<String> = arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            fmt = fmt.with_header(Some(header));
        }
    }

    if fmt_obj.get("header_comments").is_some() {
        if fmt_obj["header_comments"].is_null() {
            fmt = fmt.with_header_comments(None);
        } else if let Some(arr) = fmt_obj["header_comments"].as_array() {
            let comments: Vec<String> = arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            fmt = fmt.with_header_comments(Some(comments));
        }
    }

    if let Some(b) = fmt_obj["skip_header_record"].as_bool() {
        fmt = fmt.with_skip_header_record(b);
    }
    if let Some(b) = fmt_obj["ignore_header_case"].as_bool() {
        fmt = fmt.with_ignore_header_case(b);
    }
    if let Some(b) = fmt_obj["trailing_delimiter"].as_bool() {
        fmt = fmt.with_trailing_delimiter(b);
    }
    if let Some(b) = fmt_obj["trim"].as_bool() {
        fmt = fmt.with_trim(b);
    }
    if let Some(b) = fmt_obj["auto_flush"].as_bool() {
        fmt = fmt.with_auto_flush(b);
    }
    if let Some(b) = fmt_obj["mutable_records"].as_bool() {
        fmt = fmt.with_mutable_records(b);
    }

    Ok(fmt)
}

/// Normalize the predefined format name to the CamelCase form accepted by Predefined::from_str.
/// Handles both CamelCase ("Excel") and UPPER_UNDERSCORE ("EXCEL", "INFORMIX_UNLOAD") forms.
fn normalize_predefined(s: &str) -> String {
    match s {
        "DEFAULT" => "Default",
        "EXCEL"   => "Excel",
        "MYSQL"   => "MySQL",
        "RFC4180" => "RFC4180",
        "TDF"     => "TDF",
        "INFORMIX_UNLOAD"     => "InformixUnload",
        "INFORMIX_UNLOAD_CSV" => "InformixUnloadCsv",
        "POSTGRESQL_CSV"      => "PostgreSQLCsv",
        "POSTGRESQL_TEXT"     => "PostgreSQLText",
        other => other,  // pass through CamelCase forms unchanged
    }.to_string()
}

fn parse_quote_mode(s: &str) -> Option<QuoteMode> {
    match s {
        "ALL"          => Some(QuoteMode::All),
        "ALL_NON_NULL" => Some(QuoteMode::AllNonNull),
        "MINIMAL"      => Some(QuoteMode::Minimal),
        "NON_NUMERIC"  => Some(QuoteMode::NonNumeric),
        "NONE"         => Some(QuoteMode::None),
        _              => None,
    }
}

fn quote_mode_name(qm: QuoteMode) -> &'static str {
    match qm {
        QuoteMode::All        => "ALL",
        QuoteMode::AllNonNull => "ALL_NON_NULL",
        QuoteMode::Minimal    => "MINIMAL",
        QuoteMode::NonNumeric => "NON_NUMERIC",
        QuoteMode::None       => "NONE",
    }
}

// ─── Shared writer helper ─────────────────────────────────────────────────────

struct SharedVec(Arc<Mutex<Vec<u8>>>);

impl Write for SharedVec {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

// ─── parse ────────────────────────────────────────────────────────────────────

fn handle_parse(req: &JVal) -> JVal {
    let fmt = match build_format(req) {
        Ok(f)  => f,
        Err(e) => return obj(vec![("error", jstr(e))]),
    };
    let input = match req["input"].as_str() {
        Some(s) => s.to_string(),
        None    => return obj(vec![("error", jstr("missing input"))]),
    };

    // Detect if header will be consumed from first record (empty header array = []).
    // Java resets record_number after header consumption; Rust does not.
    // When header is read from first record, subtract 1 from all record_numbers.
    let header_read_from_file = fmt.get_header().map(|h| h.is_empty()).unwrap_or(false);
    let ignore_header_case = fmt.get_ignore_header_case();

    let mut parser = match CSVParser::parse_str(&input, fmt) {
        Ok(p)  => p,
        Err(e) => return obj(vec![("error", jstr(e.to_string()))]),
    };

    let records = match parser.get_records() {
        Ok(r)  => r,
        Err(e) => return obj(vec![("error", jstr(e.to_string()))]),
    };

    let record_jsons: Vec<JVal> = records.iter().map(|rec| {
        let values: Vec<JVal> = (0..rec.size())
            .map(|i| match rec.get(i) {
                Some(s) => jstr(s),
                None    => jnull(),
            })
            .collect();
        let rn = if header_read_from_file {
            rec.get_record_number() - 1
        } else {
            rec.get_record_number()
        };
        obj(vec![
            ("values",             JVal::Array(values)),
            ("comment",            match rec.get_comment() { Some(c) => jstr(c), None => jnull() }),
            ("record_number",      ji64(rn)),
            ("character_position", ji64(rec.get_character_position())),
        ])
    }).collect();

    let mut pairs: Vec<(&str, JVal)> = vec![
        ("records", JVal::Array(record_jsons)),
    ];

    // Only emit header_map when non-null (matches Java behavior).
    if let Some(hm) = parser.get_header_map() {
        let header_map_val = build_header_map_json(&hm, ignore_header_case);
        pairs.push(("header_map", header_map_val));
    }

    obj(pairs)
}

/// Build the header_map JSON value with Java-matching key order:
/// - ignore_header_case=true: alphabetical order (Java TreeMap with CASE_INSENSITIVE_ORDER)
/// - otherwise: insertion order = by index value (Java LinkedHashMap)
fn build_header_map_json(hm: &HashMap<String, usize>, ignore_header_case: bool) -> JVal {
    let mut entries: Vec<(&String, &usize)> = hm.iter().collect();
    if ignore_header_case {
        entries.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    } else {
        entries.sort_by_key(|e| *e.1);
    }
    let mut m = JMap::new();
    for (k, v) in entries {
        m.insert(k.clone(), jusize(*v));
    }
    JVal::Object(m)
}

// ─── print ────────────────────────────────────────────────────────────────────

fn handle_print(req: &JVal) -> JVal {
    let fmt = match build_format(req) {
        Ok(f)  => f,
        Err(e) => return obj(vec![("error", jstr(e))]),
    };
    let records_arr = match req["records"].as_array() {
        Some(a) => a,
        None    => return obj(vec![("output", jstr(""))]),
    };

    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));

    // Emit header comments and header record via printer constructor.
    {
        let writer = SharedVec(buf.clone());
        let mut printer = match CSVPrinter::new(Box::new(writer), fmt.clone()) {
            Ok(p)  => p,
            Err(e) => return obj(vec![("error", jstr(e.to_string()))]),
        };
        if let Err(e) = printer.flush() {
            return obj(vec![("error", jstr(e.to_string()))]);
        }
    }

    // Append data records with correct type handling.
    for rec_val in records_arr {
        let arr = match rec_val.as_array() {
            Some(a) => a,
            None => {
                let mut row_buf: Vec<u8> = Vec::new();
                if let Err(e) = fmt.println(&mut row_buf) {
                    return obj(vec![("error", jstr(e.to_string()))]);
                }
                buf.lock().unwrap().extend_from_slice(&row_buf);
                continue;
            }
        };

        let mut row_buf: Vec<u8> = Vec::new();
        for (i, elem) in arr.iter().enumerate() {
            let new_record = i == 0;
            let (kind, val): (ValueKind, Option<&str>) = if elem.is_null() {
                (ValueKind::Null, None)
            } else if let Some(s) = elem.as_str() {
                (ValueKind::Str, Some(s))
            } else {
                // JSON number → Java Number (affects NON_NUMERIC quoting)
                let s: &'static str = Box::leak(elem.to_string().into_boxed_str());
                (ValueKind::Number, Some(s))
            };
            if let Err(e) = fmt.print_value_with_kind(val, kind, &mut row_buf, new_record) {
                return obj(vec![("error", jstr(e.to_string()))]);
            }
        }
        if let Err(e) = fmt.println(&mut row_buf) {
            return obj(vec![("error", jstr(e.to_string()))]);
        }
        buf.lock().unwrap().extend_from_slice(&row_buf);
    }

    let output = match String::from_utf8(buf.lock().unwrap().clone()) {
        Ok(s)  => s,
        Err(e) => return obj(vec![("error", jstr(e.to_string()))]),
    };
    obj(vec![("output", jstr(output))])
}

// ─── format ───────────────────────────────────────────────────────────────────

fn handle_format(req: &JVal) -> JVal {
    let fmt = match build_format(req) {
        Ok(f)  => f,
        Err(e) => return obj(vec![
            ("valid",          jbool(false)),
            ("validate_error", jstr(e)),
        ]),
    };

    // In Java, CSVFormat constructor calls validate(); in Rust it doesn't.
    // Explicitly validate here. On failure return only valid+validate_error.
    match fmt.validate() {
        Err(e) => {
            return obj(vec![
                ("valid",          jbool(false)),
                ("validate_error", jstr(bare_error(&e))),
            ]);
        }
        Ok(_) => {}
    }

    let quote_mode_val: JVal = match fmt.get_quote_mode() {
        None     => jnull(),
        Some(qm) => jstr(quote_mode_name(qm)),
    };

    let header_val: JVal = match fmt.get_header() {
        None    => jnull(),
        Some(h) => JVal::Array(h.into_iter().map(|s| jstr(s)).collect()),
    };

    let header_comments_val: JVal = match fmt.get_header_comments() {
        None    => jnull(),
        Some(c) => JVal::Array(c.into_iter().map(|s| jstr(s)).collect()),
    };

    obj(vec![
        ("delimiter",                  jstr(fmt.get_delimiter().to_string())),
        ("quote",                      char_to_jval(fmt.get_quote_character())),
        ("quote_mode",                 quote_mode_val),
        ("comment_marker",             char_to_jval(fmt.get_comment_marker())),
        ("escape",                     char_to_jval(fmt.get_escape_character())),
        ("ignore_surrounding_spaces",  jbool(fmt.get_ignore_surrounding_spaces())),
        ("ignore_empty_lines",         jbool(fmt.get_ignore_empty_lines())),
        ("record_separator",           str_opt_to_jval(fmt.get_record_separator())),
        ("null_string",                str_opt_to_jval(fmt.get_null_string())),
        ("header",                     header_val),
        ("header_comments",            header_comments_val),
        ("skip_header_record",         jbool(fmt.get_skip_header_record())),
        ("ignore_header_case",         jbool(fmt.get_ignore_header_case())),
        ("trailing_delimiter",         jbool(fmt.get_trailing_delimiter())),
        ("trim",                       jbool(fmt.get_trim())),
        ("auto_flush",                 jbool(fmt.get_auto_flush())),
        ("allow_missing_column_names", jbool(fmt.get_allow_missing_column_names())),
        ("valid",                      jbool(true)),
        ("validate_error",             jnull()),
        ("to_string",                  jstr(fmt.to_string())),
    ])
}

// ─── mutate ───────────────────────────────────────────────────────────────────

fn handle_mutate(req: &JVal) -> JVal {
    let fmt = match build_format(req) {
        Ok(f)  => f,
        Err(e) => return obj(vec![("error", jstr(e))]),
    };

    let values_arr = match req["values"].as_array() {
        Some(a) => a,
        None    => return obj(vec![("error", jstr("missing values"))]),
    };

    let values: Vec<Option<String>> = values_arr.iter().map(|v| {
        if v.is_null() { None } else { v.as_str().map(|s| s.to_string()) }
    }).collect();

    let mapping: Option<Arc<HashMap<String, usize>>> = fmt.get_header().map(|header| {
        let mut m = HashMap::new();
        for (i, name) in header.iter().enumerate() {
            m.insert(name.clone(), i);
        }
        Arc::new(m)
    });

    let empty_ops: Vec<JVal> = vec![];
    let ops = req["ops"].as_array().unwrap_or(&empty_ops);

    // Build original immutable record (as baseline for original_unchanged check).
    let original = CSVRecord::new(values.clone(), mapping.clone(), None, 0, 0);
    let mut current = CSVRecord::new(values.clone(), mapping.clone(), None, 0, 0);

    for op in ops {
        let op_name = op["op"].as_str().unwrap_or("");
        match op_name {
            "set" => {
                if let Some(idx) = op["index"].as_i64() {
                    let val = json_opt_str(&op["value"]);
                    current = with_value_by_index(&current, idx as usize, val);
                } else if let Some(name) = op["name"].as_str() {
                    let val = json_opt_str(&op["value"]);
                    match with_value_by_name(&current, name, val) {
                        Ok(r)  => current = r,
                        Err(e) => return obj(vec![("error", jstr(e.to_string()))]),
                    }
                }
            }
            "set_comment" => {
                let comment = if op["comment"].is_null() {
                    None
                } else {
                    op["comment"].as_str().map(|s| s.to_string())
                };
                current = with_comment_fn(&current, comment);
            }
            _ => {}
        }
    }

    let result_values: Vec<JVal> = (0..current.size())
        .map(|i| match current.get(i) { Some(s) => jstr(s), None => jnull() })
        .collect();
    let result_comment = match current.get_comment() {
        Some(c) => jstr(c),
        None    => jnull(),
    };

    // original_unchanged: with_value_by_index / with_comment_fn always produce new records,
    // so original is immutably unchanged.
    let orig_vals: Vec<Option<String>> = (0..original.size())
        .map(|i| original.get(i).map(|s| s.to_string()))
        .collect();
    let original_unchanged = orig_vals == values;

    obj(vec![
        ("result_values",      JVal::Array(result_values)),
        ("result_comment",     result_comment),
        ("original_unchanged", jbool(original_unchanged)),
    ])
}

fn json_opt_str(v: &JVal) -> Option<String> {
    if v.is_null() { None } else { v.as_str().map(|s| s.to_string()) }
}

// ─── perf ─────────────────────────────────────────────────────────────────────

fn handle_perf(req: &JVal) -> JVal {
    let path = match req["path"].as_str() {
        Some(p) => p,
        None    => return obj(vec![("error", jstr("missing path"))]),
    };
    let iterations = match req["iterations"].as_i64() {
        Some(n) => n as usize,
        None    => return obj(vec![("error", jstr("missing iterations"))]),
    };

    let fmt = Predefined::Default.get_format();
    let file_path = std::path::Path::new(path);

    let mut samples_ms: Vec<i64> = Vec::with_capacity(iterations);
    let mut last_record_count = 0i64;

    // iteration 0 = warmup (discarded), 1..=iterations = measured
    for i in 0..=iterations {
        let file = match std::fs::File::open(file_path) {
            Ok(f)  => f,
            Err(e) => return obj(vec![("error", jstr(format!("cannot open file: {}", e)))]),
        };

        let start = Instant::now();
        let mut parser = match CSVParser::parse_reader(Box::new(file), fmt.clone()) {
            Ok(p)  => p,
            Err(e) => return obj(vec![("error", jstr(e.to_string()))]),
        };

        let mut count = 0i64;
        loop {
            match parser.next() {
                Some(Ok(_))  => count += 1,
                Some(Err(e)) => return obj(vec![("error", jstr(e.to_string()))]),
                None         => break,
            }
        }

        let elapsed_ms = start.elapsed().as_millis() as i64;
        last_record_count = count;
        if i > 0 {
            samples_ms.push(elapsed_ms);
        }
    }

    let mut sorted = samples_ms.clone();
    sorted.sort_unstable();
    let median_ms = if sorted.is_empty() { 0i64 } else { sorted[sorted.len() / 2] };

    obj(vec![
        ("samples_ms", JVal::Array(samples_ms.iter().map(|&n| ji64(n)).collect())),
        ("median_ms",  ji64(median_ms)),
        ("records",    ji64(last_record_count)),
    ])
}
