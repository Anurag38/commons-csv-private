use std::io::{self, Read};

use clap::{Parser, Subcommand};
use serde_json::Value;

use csvlib::error::CsvError;
use csvlib::format::{CsvFormat, CsvFormatBuilder};
use csvlib::parser::CsvParser;
use csvlib::quote_mode::QuoteMode;

// ---------------------------------------------------------------------------
// CLI definition
// ---------------------------------------------------------------------------

#[derive(Parser)]
#[command(name = "csvtool", about = "CSV processing tool")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse CSV from stdin, write JSON to stdout.
    Parse {
        #[arg(long, default_value = "default")]
        format: String,
        #[arg(long)]
        delimiter: Option<String>,
        #[arg(long)]
        quote: Option<String>,
        #[arg(long)]
        escape: Option<String>,
        #[arg(long)]
        comment: Option<String>,
        #[arg(long)]
        record_separator: Option<String>,
        #[arg(long)]
        null_string: Option<String>,
        /// Comma-separated list of header names
        #[arg(long)]
        header: Option<String>,
        #[arg(long)]
        skip_header_record: bool,
        #[arg(long)]
        trim: bool,
        #[arg(long)]
        ignore_empty_lines: Option<bool>,
        #[arg(long)]
        ignore_surrounding_spaces: bool,
        #[arg(long)]
        trailing_delimiter: bool,
        #[arg(long)]
        quote_mode: Option<String>,
        #[arg(long)]
        allow_missing_column_names: bool,
        #[arg(long)]
        ignore_header_case: bool,
    },
    /// Print CSV to stdout from JSON on stdin.
    Print {
        #[arg(long, default_value = "default")]
        format: String,
        #[arg(long)]
        delimiter: Option<String>,
        #[arg(long)]
        quote: Option<String>,
        #[arg(long)]
        escape: Option<String>,
        #[arg(long)]
        comment: Option<String>,
        #[arg(long)]
        record_separator: Option<String>,
        #[arg(long)]
        null_string: Option<String>,
        /// Comma-separated list of header names
        #[arg(long)]
        header: Option<String>,
        #[arg(long)]
        skip_header_record: bool,
        #[arg(long)]
        trim: bool,
        #[arg(long)]
        ignore_empty_lines: Option<bool>,
        #[arg(long)]
        ignore_surrounding_spaces: bool,
        #[arg(long)]
        trailing_delimiter: bool,
        #[arg(long)]
        quote_mode: Option<String>,
        #[arg(long)]
        allow_missing_column_names: bool,
        #[arg(long)]
        ignore_header_case: bool,
    },
}

// ---------------------------------------------------------------------------
// Shared option application
// ---------------------------------------------------------------------------

struct CommonOpts {
    format: String,
    delimiter: Option<String>,
    quote: Option<String>,
    escape: Option<String>,
    comment: Option<String>,
    record_separator: Option<String>,
    null_string: Option<String>,
    header: Option<String>,
    skip_header_record: bool,
    trim: bool,
    ignore_empty_lines: Option<bool>,
    ignore_surrounding_spaces: bool,
    trailing_delimiter: bool,
    quote_mode: Option<String>,
    allow_missing_column_names: bool,
    ignore_header_case: bool,
}

fn parse_quote_mode(s: &str) -> Result<QuoteMode, CsvError> {
    match s.to_ascii_lowercase().as_str() {
        "all" => Ok(QuoteMode::All),
        "all_non_null" | "allnonnull" => Ok(QuoteMode::AllNonNull),
        "minimal" => Ok(QuoteMode::Minimal),
        "non_numeric" | "nonnumeric" => Ok(QuoteMode::NonNumeric),
        "none" => Ok(QuoteMode::None),
        other => Err(CsvError::Format(format!("Unknown quote mode: {}", other))),
    }
}

fn build_format(opts: &CommonOpts) -> Result<CsvFormat, CsvError> {
    let base = CsvFormat::from_name(&opts.format)?;
    let mut builder = CsvFormatBuilder::create_from(base);

    if let Some(ref d) = opts.delimiter {
        builder = builder.set_delimiter(d.as_str());
    }
    if let Some(ref q) = opts.quote {
        if q == "none" || q.is_empty() {
            builder = builder.set_quote_character(None);
        } else {
            let ch = q.chars().next().ok_or_else(|| CsvError::Format("Empty quote char".to_string()))?;
            builder = builder.set_quote_character(Some(ch));
        }
    }
    if let Some(ref e) = opts.escape {
        let ch = e.chars().next().ok_or_else(|| CsvError::Format("Empty escape char".to_string()))?;
        builder = builder.set_escape_character(Some(ch));
    }
    if let Some(ref c) = opts.comment {
        let ch = c.chars().next().ok_or_else(|| CsvError::Format("Empty comment char".to_string()))?;
        builder = builder.set_comment_marker(Some(ch));
    }
    if let Some(ref rs) = opts.record_separator {
        let unescaped = unescape_str(rs);
        builder = builder.set_record_separator(Some(unescaped));
    }
    if let Some(ref ns) = opts.null_string {
        builder = builder.set_null_string(Some(ns.clone()));
    }
    if let Some(ref h) = opts.header {
        let headers: Vec<&str> = h.split(',').collect();
        builder = builder.set_header(&headers);
    }
    if opts.skip_header_record {
        builder = builder.set_skip_header_record(true);
    }
    if opts.trim {
        builder = builder.set_trim(true);
    }
    if let Some(iel) = opts.ignore_empty_lines {
        builder = builder.set_ignore_empty_lines(iel);
    }
    if opts.ignore_surrounding_spaces {
        builder = builder.set_ignore_surrounding_spaces(true);
    }
    if opts.trailing_delimiter {
        builder = builder.set_trailing_delimiter(true);
    }
    if let Some(ref qm) = opts.quote_mode {
        let mode = parse_quote_mode(qm)?;
        builder = builder.set_quote_mode(Some(mode));
    }
    if opts.allow_missing_column_names {
        builder = builder.set_allow_missing_column_names(true);
    }
    if opts.ignore_header_case {
        builder = builder.set_ignore_header_case(true);
    }

    let fmt = builder.build();
    fmt.validate()?;
    Ok(fmt)
}

/// Handle simple escape sequences in record separator strings like \r, \n.
fn unescape_str(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => result.push('\n'),
                Some('r') => result.push('\r'),
                Some('t') => result.push('\t'),
                Some(other) => { result.push('\\'); result.push(other); }
                None => result.push('\\'),
            }
        } else {
            result.push(c);
        }
    }
    result
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), CsvError> {
    match cli.command {
        Commands::Parse {
            format, delimiter, quote, escape, comment, record_separator,
            null_string, header, skip_header_record, trim, ignore_empty_lines,
            ignore_surrounding_spaces, trailing_delimiter, quote_mode,
            allow_missing_column_names, ignore_header_case,
        } => {
            let opts = CommonOpts {
                format, delimiter, quote, escape, comment, record_separator,
                null_string, header, skip_header_record, trim, ignore_empty_lines,
                ignore_surrounding_spaces, trailing_delimiter, quote_mode,
                allow_missing_column_names, ignore_header_case,
            };
            let fmt = build_format(&opts)?;
            run_parse(fmt)
        }
        Commands::Print {
            format, delimiter, quote, escape, comment, record_separator,
            null_string, header, skip_header_record, trim, ignore_empty_lines,
            ignore_surrounding_spaces, trailing_delimiter, quote_mode,
            allow_missing_column_names, ignore_header_case,
        } => {
            let opts = CommonOpts {
                format, delimiter, quote, escape, comment, record_separator,
                null_string, header, skip_header_record, trim, ignore_empty_lines,
                ignore_surrounding_spaces, trailing_delimiter, quote_mode,
                allow_missing_column_names, ignore_header_case,
            };
            let fmt = build_format(&opts)?;
            run_print(fmt)
        }
    }
}

// ---------------------------------------------------------------------------
// parse subcommand
// ---------------------------------------------------------------------------

fn run_parse(fmt: CsvFormat) -> Result<(), CsvError> {
    let stdin = io::stdin();
    let mut input = Vec::new();
    stdin.lock().read_to_end(&mut input).map_err(CsvError::Io)?;

    let null_string = fmt.get_null_string().map(|s| s.to_string());

    let mut parser = CsvParser::new(std::io::Cursor::new(input), fmt)
        .map_err(|e| CsvError::Format(e.to_string()))?;

    let records = parser.get_records()?;
    let header_names = parser.get_header_names();
    let header_comment = parser.get_header_comment();
    let trailer_comment = parser.get_trailer_comment();

    // Build output JSON
    let mut out = String::new();
    out.push_str("{\"records\":[");
    for (ri, record) in records.iter().enumerate() {
        if ri > 0 { out.push(','); }
        out.push('[');
        for (fi, field) in record.iter().enumerate() {
            if fi > 0 { out.push(','); }
            // A field equal to the null_string serializes as JSON null
            if let Some(ref ns) = null_string {
                if field == ns.as_str() {
                    out.push_str("null");
                    continue;
                }
            }
            // Serialize as JSON string
            out.push('"');
            for ch in field.chars() {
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
        }
        out.push(']');
    }
    out.push_str("],\"headerNames\":");
    if header_names.is_empty() {
        out.push_str("null");
    } else {
        out.push('[');
        for (i, h) in header_names.iter().enumerate() {
            if i > 0 { out.push(','); }
            out.push('"');
            for ch in h.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    c => out.push(c),
                }
            }
            out.push('"');
        }
        out.push(']');
    }
    out.push_str(",\"headerComment\":");
    match header_comment {
        None => out.push_str("null"),
        Some(c) => {
            out.push('"');
            for ch in c.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    c => out.push(c),
                }
            }
            out.push('"');
        }
    }
    out.push_str(",\"trailerComment\":");
    match trailer_comment {
        None => out.push_str("null"),
        Some(c) => {
            out.push('"');
            for ch in c.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    c => out.push(c),
                }
            }
            out.push('"');
        }
    }
    out.push('}');
    out.push('\n');

    print!("{}", out);
    Ok(())
}

// ---------------------------------------------------------------------------
// print subcommand
// ---------------------------------------------------------------------------

fn run_print(fmt: CsvFormat) -> Result<(), CsvError> {
    let stdin = io::stdin();
    let mut input = String::new();
    stdin.lock().read_to_string(&mut input).map_err(CsvError::Io)?;

    let json: Value = serde_json::from_str(&input)
        .map_err(|e| CsvError::Format(format!("Invalid JSON input: {}", e)))?;

    let obj = json.as_object()
        .ok_or_else(|| CsvError::Format("JSON input must be an object".to_string()))?;

    let records = obj.get("records")
        .and_then(|v| v.as_array())
        .ok_or_else(|| CsvError::Format("JSON input must have 'records' array".to_string()))?;

    let header_comment = obj.get("headerComment").and_then(|v| v.as_str());

    let is_non_numeric = fmt.get_quote_mode() == Some(QuoteMode::NonNumeric);

    let stdout = io::stdout();
    let mut printer = fmt.print(stdout.lock())?;

    // Print header comment if present
    if let Some(hc) = header_comment {
        printer.print_comment(hc)?;
    }

    // Print records
    for record_val in records {
        let fields = record_val.as_array()
            .ok_or_else(|| CsvError::Format("Each record must be an array".to_string()))?;
        for field in fields {
            match field {
                Value::Null => {
                    printer.print(None)?;
                }
                Value::String(s) => {
                    printer.print(Some(s.as_str()))?;
                }
                Value::Number(n) => {
                    if is_non_numeric {
                        printer.print_numeric(&n.to_string())?;
                    } else {
                        printer.print(Some(&n.to_string()))?;
                    }
                }
                Value::Bool(b) => {
                    printer.print(Some(if *b { "true" } else { "false" }))?;
                }
                other => {
                    printer.print(Some(&other.to_string()))?;
                }
            }
        }
        printer.println()?;
    }

    printer.flush()?;
    Ok(())
}
