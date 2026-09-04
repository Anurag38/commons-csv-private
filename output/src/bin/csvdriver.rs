/// csvdriver — command-line driver for commons_csv.
///
/// Subcommands:
///   parse  <format>     Read CSV from stdin, emit JSON records.
///   print  <format>     Read JSON array-of-arrays from stdin, emit {"output":"..."}.
///   format <format> <values-json>  Format a single record, emit {"formatted":"..."}.
///   bench  <format> <file> <iters> Benchmark parsing, emit {"median_ms":N,"samples":[...]}.
use std::io::{self, BufReader, Cursor, Read, Write};

use indexmap::IndexMap;

use commons_csv::format::CSVFormat;
use commons_csv::parser::{CSVParser, CSVParserBorrow};
use commons_csv::printer::CSVPrinter;
use commons_csv::quote_mode::QuoteMode;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: csvdriver <parse|print|format|bench> [args...]");
        std::process::exit(1);
    }

    match args[1].as_str() {
        "parse" => cmd_parse(&args[2..]),
        "print" => cmd_print(&args[2..]),
        "format" => cmd_format(&args[2..]),
        "bench" => cmd_bench(&args[2..]),
        other => {
            eprintln!("Unknown subcommand: {}", other);
            eprintln!("Usage: csvdriver <parse|print|format|bench> [args...]");
            std::process::exit(1);
        }
    }
}

// ---------------------------------------------------------------------------
// Format resolution
// ---------------------------------------------------------------------------

/// Resolve a format name to CSVFormat, or return an error string (without JSON wrapper).
/// Error strings are ready to be prefixed with "IllegalArgumentException: ".
fn resolve_format(name: &str) -> std::result::Result<CSVFormat, String> {
    match name {
        "Default" => Ok(CSVFormat::default_format()),
        "RFC4180" => Ok(CSVFormat::rfc4180()),
        "Excel" => Ok(CSVFormat::excel()),
        "TDF" => Ok(CSVFormat::tdf()),
        "MySQL" => Ok(CSVFormat::mysql()),
        "PostgreSQL_CSV" => Ok(CSVFormat::postgresql_csv()),
        "PostgreSQL_Text" => Ok(CSVFormat::postgresql_text()),
        "InformixUnload" => Ok(CSVFormat::informix_unload()),
        "InformixUnloadCsv" => Ok(CSVFormat::informix_unload_csv()),

        // Extended formats
        "Default_FirstRecordHeader" => Ok(CSVFormat::default_format().with_first_record_as_header()),
        // Default_SkipHeader: same as Default_FirstRecordHeader — consume first record as header
        "Default_SkipHeader" => Ok(CSVFormat::default_format().with_first_record_as_header()),
        "Default_WithComments" => {
            CSVFormat::default_format()
                .with_comment_marker(Some('#'))
                .map_err(|e| strip_invalid_prefix(&e.to_string()))
        }
        "Default_WithComments_Semicolon" => {
            CSVFormat::default_format()
                .with_comment_marker(Some(';'))
                .map_err(|e| strip_invalid_prefix(&e.to_string()))
        }
        "Default_QuoteAll" => Ok(CSVFormat::default_format().with_quote_mode(QuoteMode::ALL)),
        "Default_QuoteAllNonNull" => Ok(CSVFormat::default_format().with_quote_mode(QuoteMode::ALL_NON_NULL)),
        "Default_QuoteNonNumeric" => Ok(CSVFormat::default_format().with_quote_mode(QuoteMode::NON_NUMERIC)),
        "Default_QuoteNone" => {
            // QuoteMode::NONE requires an escape character; use backslash
            let fmt = CSVFormat::default_format()
                .with_escape(Some('\\'))
                .map_err(|e| strip_invalid_prefix(&e.to_string()))?;
            Ok(fmt.with_quote_mode(QuoteMode::NONE))
        }

        // Invalid formats — build without triggering validate_panic, then validate explicitly
        "Invalid_DelimEqualsQuote" => {
            // delimiter='"', quote='"' -> will fail validation
            let fmt = CSVFormat::new_format('"')
                .map_err(|e| strip_invalid_prefix(&e.to_string()))?;
            // now set quote to same as delimiter
            match fmt.with_quote(Some('"')) {
                Ok(_) => Err("should have failed".to_string()),
                Err(e) => Err(strip_invalid_prefix(&e.to_string())),
            }
        }
        "Invalid_NewlineDelimiter" => {
            match CSVFormat::new_format('\n') {
                Ok(_) => Err("should have failed".to_string()),
                Err(e) => Err(strip_invalid_prefix(&e.to_string())),
            }
        }
        "Invalid_DuplicateHeaders" => {
            // Build format with duplicate header ["name", "age", "name"]
            let header = vec!["name".to_string(), "age".to_string(), "name".to_string()];
            match CSVFormat::default_format().with_header_vec(Some(header)) {
                Ok(_) => Err("should have failed".to_string()),
                Err(e) => Err(strip_invalid_prefix(&e.to_string())),
            }
        }
        "Invalid_QuoteNoneNoEscape" => {
            // Build default format (has quote='"', no escape) and set quote_mode=NONE
            // WITHOUT calling validate_panic (use with_quote_mode_raw), then validate explicitly
            let fmt = CSVFormat::default_format().with_quote_mode_raw(QuoteMode::NONE);
            // fmt has no escape char, so validation should fail
            match fmt.validate() {
                Ok(_) => Err("should have failed".to_string()),
                Err(e) => Err(strip_invalid_prefix(&e.to_string())),
            }
        }

        other => Err(format!("Unknown format: {}", other)),
    }
}

/// Strip the "Invalid CSV format: " prefix added by CsvError::InvalidFormat Display.
fn strip_invalid_prefix(msg: &str) -> String {
    if let Some(stripped) = msg.strip_prefix("Invalid CSV format: ") {
        stripped.to_string()
    } else {
        msg.to_string()
    }
}

// ---------------------------------------------------------------------------
// JSON helpers (no serde dependency)
// ---------------------------------------------------------------------------

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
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
    out
}

fn json_string(s: &str) -> String {
    format!("\"{}\"", escape_json_str(s))
}

fn json_opt_string(v: &Option<String>) -> String {
    match v {
        Some(s) => json_string(s),
        None => "null".to_string(),
    }
}

/// Emit an error JSON object to stdout.
fn emit_error(prefix: &str, msg: &str) {
    let full = format!("{}{}", prefix, msg);
    println!("{}", format!("{{\"error\":{}}}", json_string(&full)));
}

// ---------------------------------------------------------------------------
// parse command
// ---------------------------------------------------------------------------

fn cmd_parse(args: &[String]) {
    if args.is_empty() {
        eprintln!("parse: expected <format>");
        std::process::exit(1);
    }
    let fmt_name = &args[0];

    let format = match resolve_format(fmt_name) {
        Ok(f) => f,
        Err(e) => {
            emit_error("IllegalArgumentException: ", &e);
            return;
        }
    };

    // Read all stdin — lenient UTF-8 decode (mirrors Java's StandardCharsets.UTF_8)
    let mut raw = Vec::new();
    io::stdin().read_to_end(&mut raw).unwrap();
    let input = String::from_utf8_lossy(&raw).into_owned();

    let reader = BufReader::new(Cursor::new(input.into_bytes()));
    let mut parser = match CSVParser::new(reader, format) {
        Ok(p) => p,
        Err(e) => {
            let msg = io_error_msg(&e);
            emit_error("IllegalStateException: ", &msg);
            return;
        }
    };

    // Collect all records
    let mut records: Vec<commons_csv::record::CSVRecord> = Vec::new();
    loop {
        match parser.next_record() {
            Ok(Some(rec)) => records.push(rec),
            Ok(None) => break,
            Err(e) => {
                let msg = io_error_msg(&e);
                emit_error("IllegalStateException: ", &msg);
                return;
            }
        }
    }

    let header_map = parser.get_header_map();
    emit_parse_result(&records, &header_map);
}

fn io_error_msg(e: &commons_csv::error::CsvError) -> String {
    use commons_csv::error::CsvError;
    match e {
        CsvError::Io(io_err) => {
            format!("IOException reading next record: java.io.IOException: {}", io_err)
        }
        other => format!("IOException reading next record: java.io.IOException: {}", other),
    }
}

fn emit_parse_result(
    records: &[commons_csv::record::CSVRecord],
    header_map: &Option<IndexMap<String, usize>>,
) {
    let stdout = io::stdout();
    let mut out = stdout.lock();

    // headerMap
    let hmap_str = match header_map {
        None => "{}".to_string(),
        Some(map) if map.is_empty() => "{}".to_string(),
        Some(map) => {
            let pairs: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}:{}", json_string(k), v))
                .collect();
            format!("{{{}}}", pairs.join(","))
        }
    };

    // records array
    let mut rec_parts: Vec<String> = Vec::new();
    for rec in records {
        let values_parts: Vec<String> = rec.iter()
            .map(|v| match v {
                Some(s) => json_string(s),
                None => "null".to_string(),
            })
            .collect();
        let values_arr = format!("[{}]", values_parts.join(","));
        let comment_str = match rec.get_comment() {
            Some(c) => json_string(c),
            None => "null".to_string(),
        };
        rec_parts.push(format!(
            "{{\"recordNumber\":{},\"characterPosition\":{},\"comment\":{},\"values\":{}}}",
            rec.get_record_number(), rec.get_character_position(), comment_str, values_arr
        ));
    }
    let recs_str = format!("[{}]", rec_parts.join(","));

    writeln!(
        out,
        "{{\"recordCount\":{},\"headerMap\":{},\"records\":{}}}",
        records.len(),
        hmap_str,
        recs_str
    )
    .ok();
}

// ---------------------------------------------------------------------------
// print command
// ---------------------------------------------------------------------------

fn cmd_print(args: &[String]) {
    if args.is_empty() {
        eprintln!("print: expected <format>");
        std::process::exit(1);
    }
    let fmt_name = &args[0];

    let format = match resolve_format(fmt_name) {
        Ok(f) => f,
        Err(e) => {
            emit_error("IllegalArgumentException: ", &e);
            return;
        }
    };

    // Read JSON from stdin — lenient UTF-8 decode (mirrors Java's StandardCharsets.UTF_8)
    let mut raw = Vec::new();
    io::stdin().read_to_end(&mut raw).unwrap();
    let input = String::from_utf8_lossy(&raw).into_owned();
    let records = match parse_json_records(&input) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("print: failed to parse input JSON: {}", e);
            std::process::exit(1);
        }
    };

    let mut csv_output: Vec<u8> = Vec::new();
    let mut printer = match CSVPrinter::new(&mut csv_output, format) {
        Ok(p) => p,
        Err(e) => {
            use commons_csv::error::CsvError;
            let msg = match e {
                CsvError::InvalidFormat(m) => m,
                other => other.to_string(),
            };
            emit_error("IllegalArgumentException: ", &msg);
            return;
        }
    };

    for row in &records {
        for (i, val) in row.iter().enumerate() {
            let result = if i == 0 {
                printer.print(val.as_deref())
            } else {
                printer.print(val.as_deref())
            };
            if let Err(e) = result {
                use commons_csv::error::CsvError;
                let msg = match e {
                    CsvError::InvalidFormat(m) => m,
                    other => other.to_string(),
                };
                emit_error("IllegalArgumentException: ", &msg);
                return;
            }
        }
        if let Err(e) = printer.println() {
            use commons_csv::error::CsvError;
            let msg = match e {
                CsvError::InvalidFormat(m) => m,
                other => other.to_string(),
            };
            emit_error("IllegalArgumentException: ", &msg);
            return;
        }
    }
    drop(printer);

    let csv_str = String::from_utf8_lossy(&csv_output);
    println!("{{\"output\":{}}}", json_string(&csv_str));
}

// ---------------------------------------------------------------------------
// format command
// ---------------------------------------------------------------------------

fn cmd_format(args: &[String]) {
    if args.len() < 2 {
        eprintln!("format: expected <format> <values-json>");
        std::process::exit(1);
    }
    let fmt_name = &args[0];
    let values_json = &args[1];

    let format = match resolve_format(fmt_name) {
        Ok(f) => f,
        Err(e) => {
            emit_error("IllegalArgumentException: ", &e);
            return;
        }
    };

    let values = match parse_json_value_array(values_json) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("format: failed to parse values JSON: {}", e);
            std::process::exit(1);
        }
    };

    // Use CSVPrinter to handle null values correctly
    let mut csv_output: Vec<u8> = Vec::new();
    {
        let mut printer = match CSVPrinter::new(&mut csv_output, format) {
            Ok(p) => p,
            Err(e) => {
                use commons_csv::error::CsvError;
                let msg = match e {
                    CsvError::InvalidFormat(m) => m,
                    other => strip_invalid_prefix(&other.to_string()),
                };
                emit_error("IllegalArgumentException: ", &msg);
                return;
            }
        };
        for val in &values {
            if let Err(e) = printer.print(val.as_deref()) {
                use commons_csv::error::CsvError;
                let msg = match e {
                    CsvError::InvalidFormat(m) => m,
                    other => strip_invalid_prefix(&other.to_string()),
                };
                emit_error("IllegalArgumentException: ", &msg);
                return;
            }
        }
        // Don't print record separator for format command — drop printer without println
    }
    // Trim record separator at end (format() returns trimmed result)
    let csv_str = String::from_utf8_lossy(&csv_output);
    let formatted = csv_str.trim_end_matches(|c| c == '\r' || c == '\n').to_string();
    println!("{{\"formatted\":{}}}", json_string(&formatted));
}

// ---------------------------------------------------------------------------
// bench command
// ---------------------------------------------------------------------------

fn cmd_bench(args: &[String]) {
    if args.len() < 3 {
        eprintln!("bench: expected <format> <file> <iters>");
        std::process::exit(1);
    }
    let fmt_name = &args[0];
    let file_path = &args[1];
    let iters: usize = args[2].parse().unwrap_or(7);

    let format = match resolve_format(fmt_name) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("bench: invalid format: {}", e);
            std::process::exit(1);
        }
    };

    // Decode ONCE before the timed loop (lenient UTF-8, mirrors Java's StandardCharsets.UTF_8)
    let input_str = {
        let raw = match std::fs::read(file_path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("bench: failed to read file: {}", e);
                std::process::exit(1);
            }
        };
        String::from_utf8_lossy(&raw).into_owned()
    };
    let input_bytes = input_str.into_bytes();

    let mut samples: Vec<u128> = Vec::with_capacity(iters);

    for _ in 0..iters {
        let start = std::time::Instant::now();
        let cursor = Cursor::new(input_bytes.as_slice());
        let reader = BufReader::new(cursor);
        let mut parser = match CSVParserBorrow::new(reader, &format) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("bench: parser init failed: {}", e);
                std::process::exit(1);
            }
        };
        loop {
            match parser.next_record() {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(e) => {
                    eprintln!("bench: parse error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        samples.push(start.elapsed().as_millis());
    }

    let mut sorted = samples.clone();
    sorted.sort_unstable();
    let median = sorted[sorted.len() / 2];
    let samples_str: Vec<String> = samples.iter().map(|s| s.to_string()).collect();
    println!("{{\"median_ms\":{},\"samples\":[{}]}}", median, samples_str.join(","));
}

// ---------------------------------------------------------------------------
// Minimal JSON parsing for driver input
// ---------------------------------------------------------------------------

/// Parse a JSON array of arrays with nullable string elements.
/// Input: `[["Alice","30",null],["Bob",null,"25"]]`
fn parse_json_records(input: &str) -> Result<Vec<Vec<Option<String>>>, String> {
    let input = input.trim();
    if input == "null" || input == "[]" {
        return Ok(vec![]);
    }
    // Expect outer array
    if !input.starts_with('[') || !input.ends_with(']') {
        return Err(format!("expected JSON array, got: {}", &input[..input.len().min(40)]));
    }
    let inner = &input[1..input.len() - 1];
    if inner.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut records = Vec::new();
    let mut pos = 0;
    let chars: Vec<char> = inner.chars().collect();
    while pos < chars.len() {
        // skip whitespace
        while pos < chars.len() && chars[pos].is_whitespace() {
            pos += 1;
        }
        if pos >= chars.len() {
            break;
        }
        if chars[pos] == ',' {
            pos += 1;
            continue;
        }
        if chars[pos] == '[' {
            let (row, end) = parse_json_string_array_from(&chars, pos)?;
            records.push(row);
            pos = end;
        } else {
            return Err(format!("expected '[' at position {}", pos));
        }
    }
    Ok(records)
}

fn parse_json_string_array_from(
    chars: &[char],
    start: usize,
) -> Result<(Vec<Option<String>>, usize), String> {
    // start points to '['
    let mut pos = start + 1;
    let mut items: Vec<Option<String>> = Vec::new();
    while pos < chars.len() {
        // skip whitespace
        while pos < chars.len() && chars[pos].is_whitespace() {
            pos += 1;
        }
        if pos >= chars.len() {
            return Err("unterminated array".to_string());
        }
        if chars[pos] == ']' {
            return Ok((items, pos + 1));
        }
        if chars[pos] == ',' {
            pos += 1;
            continue;
        }
        if chars[pos] == '"' {
            let (s, end) = parse_json_string_from(chars, pos)?;
            items.push(Some(s));
            pos = end;
        } else if chars[pos..].starts_with(&['n', 'u', 'l', 'l']) {
            items.push(None);
            pos += 4;
        } else {
            // Try to read a non-string value (number, bool, etc.) as string
            let mut end = pos;
            while end < chars.len() && chars[end] != ',' && chars[end] != ']' {
                end += 1;
            }
            let val: String = chars[pos..end].iter().collect();
            items.push(Some(val.trim().to_string()));
            pos = end;
        }
    }
    Err("unterminated array".to_string())
}

fn parse_json_string_from(chars: &[char], start: usize) -> Result<(String, usize), String> {
    // start points to '"'
    let mut pos = start + 1;
    let mut s = String::new();
    while pos < chars.len() {
        let c = chars[pos];
        if c == '"' {
            return Ok((s, pos + 1));
        }
        if c == '\\' {
            pos += 1;
            if pos >= chars.len() {
                return Err("unexpected end of escape".to_string());
            }
            let esc = chars[pos];
            match esc {
                '"' => s.push('"'),
                '\\' => s.push('\\'),
                '/' => s.push('/'),
                'n' => s.push('\n'),
                'r' => s.push('\r'),
                't' => s.push('\t'),
                'b' => s.push('\x08'),
                'f' => s.push('\x0c'),
                'u' => {
                    if pos + 4 < chars.len() {
                        let hex: String = chars[pos + 1..pos + 5].iter().collect();
                        if let Ok(n) = u32::from_str_radix(&hex, 16) {
                            if let Some(ch) = char::from_u32(n) {
                                s.push(ch);
                            }
                        }
                        pos += 4;
                    }
                }
                other => {
                    s.push('\\');
                    s.push(other);
                }
            }
        } else {
            s.push(c);
        }
        pos += 1;
    }
    Err("unterminated string".to_string())
}

/// Parse a flat JSON array of nullable strings: `["Alice","30",null]`
fn parse_json_value_array(input: &str) -> Result<Vec<Option<String>>, String> {
    let input = input.trim();
    if !input.starts_with('[') || !input.ends_with(']') {
        return Err(format!("expected JSON array"));
    }
    let chars: Vec<char> = input.chars().collect();
    let (items, _) = parse_json_string_array_from(&chars, 0)?;
    Ok(items)
}
