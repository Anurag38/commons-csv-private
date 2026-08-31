use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use commons_csv::{CsvFormat, CsvFormatBuilder};

fn get_format(name: &str) -> CsvFormat {
    match name {
        "DEFAULT" => CsvFormat::default_format(),
        "DEFAULT_NOSPACE" => CsvFormat::default_format().builder()
            .set_ignore_surrounding_spaces(false)
            .get(),
        "RFC4180" => CsvFormat::rfc4180(),
        "EXCEL" => CsvFormat::excel(),
        "TDF" => CsvFormat::tdf(),
        "MYSQL" => CsvFormat::mysql(),
        "ORACLE" => CsvFormat::oracle(),
        "POSTGRESQL_CSV" => CsvFormat::postgresql_csv(),
        "POSTGRESQL_TEXT" => CsvFormat::postgresql_text(),
        "INFORMIX_UNLOAD" => CsvFormat::informix_unload(),
        "INFORMIX_UNLOAD_CSV" => CsvFormat::informix_unload_csv(),
        "MONGODB_CSV" => CsvFormat::mongodb_csv(),
        "MONGODB_TSV" => CsvFormat::mongodb_tsv(),
        _ => panic!("unknown format: {}", name),
    }
}

/// JSON string escape: same semantics as RefDriver.esc().
/// Returns "null" for None, or a quoted+escaped JSON string for Some.
fn esc(s: Option<&str>) -> String {
    let s = match s {
        None => return "null".to_string(),
        Some(v) => v,
    };
    let mut b = String::with_capacity(s.len() + 2);
    b.push('"');
    for c in s.chars() {
        match c {
            '"' => b.push_str("\\\""),
            '\\' => b.push_str("\\\\"),
            '\n' => b.push_str("\\n"),
            '\r' => b.push_str("\\r"),
            '\t' => b.push_str("\\t"),
            '\x08' => b.push_str("\\b"),
            '\x0C' => b.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                b.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => b.push(c),
        }
    }
    b.push('"');
    b
}

/// Parse a JSON array of strings (or nulls) from a line.
fn parse_json_array(s: &str) -> Vec<Option<String>> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    let n = bytes.len();
    // skip to '['
    while i < n && bytes[i] != b'[' { i += 1; }
    i += 1; // skip '['
    loop {
        // skip spaces and commas
        while i < n && (bytes[i] == b' ' || bytes[i] == b',') { i += 1; }
        if i >= n || bytes[i] == b']' { break; }
        if bytes[i] == b'n' {
            // null
            out.push(None);
            i += 4;
        } else if bytes[i] == b'"' {
            i += 1;
            let mut val = String::new();
            while i < n {
                let c = bytes[i];
                i += 1;
                if c == b'\\' && i < n {
                    let e = bytes[i]; i += 1;
                    match e {
                        b'n' => val.push('\n'),
                        b'r' => val.push('\r'),
                        b't' => val.push('\t'),
                        b'b' => val.push('\x08'),
                        b'f' => val.push('\x0C'),
                        b'"' => val.push('"'),
                        b'\\' => val.push('\\'),
                        b'u' => {
                            if i + 4 <= n {
                                let hex = std::str::from_utf8(&bytes[i..i+4]).unwrap_or("0000");
                                let cp = u32::from_str_radix(hex, 16).unwrap_or(0);
                                val.push(char::from_u32(cp).unwrap_or('\0'));
                                i += 4;
                            }
                        }
                        _ => val.push(e as char),
                    }
                } else if c == b'"' {
                    break;
                } else {
                    val.push(c as char);
                }
            }
            out.push(Some(val));
        } else {
            i += 1;
        }
    }
    out
}

fn mode_parse(format_name: &str, input_file: &str) -> io::Result<()> {
    let fmt = get_format(format_name);
    let file = File::open(input_file)?;
    let mut parser = fmt.parse(file).map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());

    loop {
        match parser.next_record().map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))? {
            None => break,
            Some(rec) => {
                out.write_all(b"{\"values\":[")?;
                let vals = rec.values();
                for (i, v) in vals.iter().enumerate() {
                    if i > 0 { out.write_all(b",")?; }
                    let s = esc(v.as_deref());
                    out.write_all(s.as_bytes())?;
                }
                out.write_all(b"],\"comment\":")?;
                let comment_s = esc(rec.comment());
                out.write_all(comment_s.as_bytes())?;
                out.write_all(b",\"recordNumber\":")?;
                write!(out, "{}", rec.record_number())?;
                out.write_all(b"}\n")?;
            }
        }
    }
    out.flush()?;
    Ok(())
}

fn mode_count(format_name: &str, input_file: &str) -> io::Result<()> {
    let fmt = get_format(format_name);
    let file = File::open(input_file)?;
    let mut parser = fmt.parse(file).map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

    let mut recs: u64 = 0;
    let mut fields: u64 = 0;
    loop {
        match parser.next_record().map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))? {
            None => break,
            Some(rec) => {
                recs += 1;
                fields += rec.size() as u64;
            }
        }
    }
    println!("records={} fields={}", recs, fields);
    Ok(())
}

fn mode_print(format_name: &str, records_file: &str) -> io::Result<()> {
    let fmt = get_format(format_name);
    let file = File::open(records_file)?;
    let reader = BufReader::new(file);

    // Collect all printed output into a String (like RefDriver's StringWriter)
    // Read all records first
    let mut record_data: Vec<Vec<Option<String>>> = Vec::new();
    for line in reader.lines() {
        let line = line?;
        if line.is_empty() { continue; }
        record_data.push(parse_json_array(&line));
    }

    let mut sw = Vec::<u8>::new();
    {
        let mut printer = fmt.print(&mut sw)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        for refs in &record_data {
            printer.print_record_owned(refs)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        }
        printer.close()
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
    }

    // The collected output as a string, then escape and print as JSON string
    let s = String::from_utf8_lossy(&sw);
    let escaped = esc(Some(&s));
    print!("{}", escaped);
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: csvtool <parse|count|print> <FORMAT> <file>");
        std::process::exit(2);
    }
    let mode = &args[1];
    let format_name = &args[2];
    let file = &args[3];

    let result = match mode.as_str() {
        "parse" => mode_parse(format_name, file),
        "count" => mode_count(format_name, file),
        "print" => mode_print(format_name, file),
        _ => {
            eprintln!("mode?");
            std::process::exit(2);
        }
    };

    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}
