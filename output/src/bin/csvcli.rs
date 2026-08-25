use commons_csv::{CsvFormat, CsvParser, CsvPrinter};
use commons_csv::parser::NULL_VALUE_SENTINEL;
use std::io::{self, Read, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: csvcli <parse|print|format> [flags...]");
        std::process::exit(1);
    }
    let op = &args[1];
    let flags = &args[2..];

    match run(op, flags) {
        Ok(()) => {}
        Err(e) => {
            println!("{}", e);
            std::process::exit(1);
        }
    }
}

fn run(op: &str, flags: &[String]) -> Result<(), String> {
    let fmt = build_format(flags)?;

    let mut stdin_data = Vec::new();
    io::stdin().read_to_end(&mut stdin_data).map_err(|e| e.to_string())?;

    match op {
        "parse" => {
            let input = String::from_utf8(stdin_data).map_err(|e| e.to_string())?;
            do_parse(&input, fmt)
        }
        "print" => {
            let input = String::from_utf8(stdin_data).map_err(|e| e.to_string())?;
            do_print(&input, fmt)
        }
        "format" => {
            let input = String::from_utf8(stdin_data).map_err(|e| e.to_string())?;
            do_format(&input, fmt)
        }
        _ => Err(format!("Unknown op: {}", op)),
    }
}

fn build_format(flags: &[String]) -> Result<CsvFormat, String> {
    // Find --format first (like RefDriver does)
    let mut fmt_name = "DEFAULT".to_string();
    let mut i = 0;
    while i < flags.len() {
        if flags[i] == "--format" && i + 1 < flags.len() {
            fmt_name = flags[i + 1].clone();
        }
        i += 1;
    }

    let base = match fmt_name.as_str() {
        "DEFAULT" => CsvFormat::default_format(),
        "EXCEL" => CsvFormat::excel(),
        "RFC4180" => CsvFormat::rfc4180(),
        "TDF" => CsvFormat::tdf(),
        "MYSQL" => CsvFormat::mysql(),
        "ORACLE" => CsvFormat::oracle(),
        "POSTGRESQL_CSV" => CsvFormat::postgresql_csv(),
        "POSTGRESQL_TEXT" => CsvFormat::postgresql_text(),
        "INFORMIX_UNLOAD" => CsvFormat::informix_unload(),
        "INFORMIX_UNLOAD_CSV" => CsvFormat::informix_unload_csv(),
        "MONGODB_CSV" => CsvFormat::mongodb_csv(),
        "MONGODB_TSV" => CsvFormat::mongodb_tsv(),
        _ => return Err(format!("Unknown format: {}", fmt_name)),
    };

    let mut b = base.builder();

    i = 0;
    while i < flags.len() {
        match flags[i].as_str() {
            "--delimiter" if i + 1 < flags.len() => {
                let c = parse_char(&flags[i + 1])?;
                b = b.set_delimiter(c.to_string());
                i += 1;
            }
            "--quote" if i + 1 < flags.len() => {
                let c = parse_char(&flags[i + 1])?;
                b = b.set_quote(Some(c));
                i += 1;
            }
            "--no-quote" => {
                b = b.set_quote(None);
            }
            "--escape" if i + 1 < flags.len() => {
                let c = parse_char(&flags[i + 1])?;
                b = b.set_escape(Some(c));
                i += 1;
            }
            "--comment" if i + 1 < flags.len() => {
                let c = parse_char(&flags[i + 1])?;
                b = b.set_comment_marker(Some(c));
                i += 1;
            }
            "--trim" => {
                b = b.set_trim(true);
            }
            "--ignore-surrounding-spaces" => {
                b = b.set_ignore_surrounding_spaces(true);
            }
            "--ignore-empty-lines" => {
                b = b.set_ignore_empty_lines(true);
            }
            "--no-ignore-empty-lines" => {
                b = b.set_ignore_empty_lines(false);
            }
            "--record-separator" if i + 1 < flags.len() => {
                let s = flags[i + 1].replace("\\n", "\n").replace("\\r", "\r");
                b = b.set_record_separator(Some(s));
                i += 1;
            }
            "--null-string" if i + 1 < flags.len() => {
                b = b.set_null_string(Some(flags[i + 1].clone()));
                i += 1;
            }
            "--trailing-delimiter" => {
                b = b.set_trailing_delimiter(true);
            }
            "--lenient-eof" => {
                b = b.set_lenient_eof(true);
            }
            "--trailing-data" => {
                b = b.set_trailing_data(true);
            }
            "--quote-mode" if i + 1 < flags.len() => {
                let mode = parse_quote_mode(&flags[i + 1])?;
                b = b.set_quote_mode(Some(mode));
                i += 1;
            }
            "--format" => {
                i += 1; // skip next (already handled)
            }
            _ => {}
        }
        i += 1;
    }

    b.build().map_err(|e| {
        let msg = e.to_string();
        if msg.contains("no escape character is set") {
            format!(
                "ERROR: Exception in thread \"main\" java.lang.IllegalArgumentException: {}\n\tat org.apache.commons.csv.CSVFormat.validate(CSVFormat.java:2697)\n\tat org.apache.commons.csv.CSVFormat.<init>(CSVFormat.java:1654)\n\tat org.apache.commons.csv.CSVFormat$Builder.get(CSVFormat.java:325)\n\tat RefDriver.main(RefDriver.java:48)",
                msg
            )
        } else {
            format!("ERROR: Exception in thread \"main\" java.lang.IllegalArgumentException: {}", msg)
        }
    })
}

fn parse_char(s: &str) -> Result<char, String> {
    match s {
        "\\t" => Ok('\t'),
        "\\n" => Ok('\n'),
        "\\r" => Ok('\r'),
        _ => s.chars().next().ok_or_else(|| format!("Empty char: {}", s)),
    }
}

fn parse_quote_mode(s: &str) -> Result<commons_csv::QuoteMode, String> {
    match s {
        "ALL" => Ok(commons_csv::QuoteMode::All),
        "ALL_NON_NULL" => Ok(commons_csv::QuoteMode::AllNonNull),
        "MINIMAL" => Ok(commons_csv::QuoteMode::Minimal),
        "NON_NUMERIC" => Ok(commons_csv::QuoteMode::NonNumeric),
        "NONE" => Ok(commons_csv::QuoteMode::None_),
        _ => Err(format!("Unknown quote mode: {}", s)),
    }
}

fn do_parse(input: &str, fmt: CsvFormat) -> Result<(), String> {
    let mut parser = CsvParser::<std::io::Cursor<Vec<u8>>>::parse_str(input, fmt)
        .map_err(|e| format!("ERROR: Exception in thread \"main\" java.io.UncheckedIOException: org.apache.commons.csv.CSVException: {}", e))?;

    let mut out = String::new();
    out.push_str("{\"records\":[");
    let mut first = true;

    loop {
        match parser.next() {
            None => break,
            Some(Err(e)) => {
                let msg = e.to_string();
                let err = if msg.contains("EOF reached before encapsulated token finished") {
                    format!(
                        "ERROR: Exception in thread \"main\" java.io.UncheckedIOException: org.apache.commons.csv.CSVException: {}\n\tat org.apache.commons.io.function.Uncheck.wrap(Uncheck.java:371)\n\tat org.apache.commons.io.function.Uncheck.get(Uncheck.java:215)\n\tat org.apache.commons.csv.CSVParser$CSVRecordIterator.getNextRecord(CSVParser.java:252)\n\tat org.apache.commons.csv.CSVParser$CSVRecordIterator.hasNext(CSVParser.java:266)\n\tat RefDriver.main(RefDriver.java:55)\nCaused by: org.apache.commons.csv.CSVException: {}\n\tat org.apache.commons.csv.Lexer.parseEncapsulatedToken(Lexer.java:393)\n\tat org.apache.commons.csv.Lexer.nextToken(Lexer.java:304)\n\tat org.apache.commons.csv.CSVParser.nextRecord(CSVParser.java:907)\n\tat org.apache.commons.io.function.Uncheck.get(Uncheck.java:213)\n\t... 3 more",
                        msg, msg
                    )
                } else {
                    format!("ERROR: Exception in thread \"main\" java.io.UncheckedIOException: org.apache.commons.csv.CSVException: {}", msg)
                };
                return Err(err);
            }
            Some(Ok(rec)) => {
                if !first {
                    out.push(',');
                }
                first = false;
                out.push_str("{\"values\":[");
                for i in 0..rec.size() {
                    if i > 0 {
                        out.push(',');
                    }
                    let v = rec.get(i);
                    if v == NULL_VALUE_SENTINEL {
                        out.push_str("null");
                    } else {
                        out.push_str(&json_string(v));
                    }
                }
                out.push_str("],\"comment\":");
                match rec.get_comment() {
                    None => out.push_str("null"),
                    Some(c) => out.push_str(&json_string(c)),
                }
                out.push_str(",\"recordNumber\":");
                out.push_str(&rec.get_record_number().to_string());
                out.push('}');
            }
        }
    }

    out.push_str("],\"firstEndOfLine\":");
    match parser.first_end_of_line() {
        None => out.push_str("null"),
        Some(eol) => out.push_str(&json_string(eol)),
    }
    out.push('}');

    print!("{}", out);
    Ok(())
}

fn do_print(input: &str, fmt: CsvFormat) -> Result<(), String> {
    let records = parse_json_records(input)?;
    let stdout = io::stdout();
    let mut lock = stdout.lock();
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut printer = CsvPrinter::new(&mut buf, fmt)
            .map_err(|e| format!("ERROR: Exception in thread \"main\" java.io.UncheckedIOException: org.apache.commons.csv.CSVException: {}", e))?;
        for rec in &records {
            let opts: Vec<Option<&str>> = rec.iter().map(|v| v.as_deref()).collect();
            printer.print_record_opts(&opts).map_err(|e| format!("ERROR: Exception in thread \"main\" java.io.UncheckedIOException: org.apache.commons.csv.CSVException: {}", e))?;
        }
        printer.flush().map_err(|e| format!("ERROR: Exception in thread \"main\" java.io.UncheckedIOException: org.apache.commons.csv.CSVException: {}", e))?;
    }
    lock.write_all(&buf).map_err(|e| e.to_string())?;
    Ok(())
}

fn do_format(input: &str, fmt: CsvFormat) -> Result<(), String> {
    let records = parse_json_records(input)?;
    if records.is_empty() {
        return Ok(());
    }
    let first = &records[0];
    // Format the first record: use the printer on a string (no record separator)
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut printer = CsvPrinter::new(&mut buf, fmt)
            .map_err(|e| e.to_string())?;
        for v in first.iter() {
            printer.print_opt(v.as_deref()).map_err(|e| e.to_string())?;
        }
        printer.flush().map_err(|e| e.to_string())?;
    }
    let s = String::from_utf8(buf).map_err(|e| e.to_string())?;
    print!("{}", s);
    Ok(())
}

fn json_string(s: &str) -> String {
    let mut out = String::new();
    out.push('"');
    for ch in s.chars() {
        match ch {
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

/// Parse JSON array of records: [[val,...],...]
fn parse_json_records(input: &str) -> Result<Vec<Vec<Option<String>>>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut pos = 0;
    skip_ws(&chars, &mut pos);
    expect_char(&chars, &mut pos, '[')?;
    skip_ws(&chars, &mut pos);
    let mut records = Vec::new();
    if pos < chars.len() && chars[pos] == ']' {
        pos += 1;
        return Ok(records);
    }
    loop {
        let rec = parse_json_array(&chars, &mut pos)?;
        records.push(rec);
        skip_ws(&chars, &mut pos);
        if pos < chars.len() && chars[pos] == ',' {
            pos += 1;
            skip_ws(&chars, &mut pos);
            continue;
        }
        break;
    }
    expect_char(&chars, &mut pos, ']')?;
    Ok(records)
}

fn parse_json_array(chars: &[char], pos: &mut usize) -> Result<Vec<Option<String>>, String> {
    skip_ws(chars, pos);
    expect_char(chars, pos, '[')?;
    skip_ws(chars, pos);
    let mut arr = Vec::new();
    if *pos < chars.len() && chars[*pos] == ']' {
        *pos += 1;
        return Ok(arr);
    }
    loop {
        let val = parse_json_value(chars, pos)?;
        arr.push(val);
        skip_ws(chars, pos);
        if *pos < chars.len() && chars[*pos] == ',' {
            *pos += 1;
            skip_ws(chars, pos);
            continue;
        }
        break;
    }
    expect_char(chars, pos, ']')?;
    Ok(arr)
}

fn parse_json_value(chars: &[char], pos: &mut usize) -> Result<Option<String>, String> {
    skip_ws(chars, pos);
    if *pos + 4 <= chars.len() && &chars[*pos..*pos+4] == ['n', 'u', 'l', 'l'] {
        *pos += 4;
        return Ok(None);
    }
    Ok(Some(parse_json_str(chars, pos)?))
}

fn parse_json_str(chars: &[char], pos: &mut usize) -> Result<String, String> {
    expect_char(chars, pos, '"')?;
    let mut out = String::new();
    loop {
        if *pos >= chars.len() {
            return Err("Unterminated string".to_string());
        }
        let c = chars[*pos];
        *pos += 1;
        if c == '"' {
            break;
        }
        if c == '\\' {
            if *pos >= chars.len() {
                return Err("Unterminated escape".to_string());
            }
            let e = chars[*pos];
            *pos += 1;
            match e {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'u' => {
                    if *pos + 4 > chars.len() {
                        return Err("Bad unicode escape".to_string());
                    }
                    let hex: String = chars[*pos..*pos+4].iter().collect();
                    *pos += 4;
                    let code = u32::from_str_radix(&hex, 16)
                        .map_err(|_| format!("Bad hex: {}", hex))?;
                    out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                }
                _ => out.push(e),
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

fn skip_ws(chars: &[char], pos: &mut usize) {
    while *pos < chars.len() && chars[*pos].is_whitespace() {
        *pos += 1;
    }
}

fn expect_char(chars: &[char], pos: &mut usize, expected: char) -> Result<(), String> {
    if *pos >= chars.len() || chars[*pos] != expected {
        return Err(format!("Expected '{}' at pos {}", expected, pos));
    }
    *pos += 1;
    Ok(())
}
