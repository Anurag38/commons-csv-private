/// csv_tool — differential CLI for the commons_csv port.
///
/// Subcommands:
///   parse  — reads CSV from stdin (or file), writes JSON records to stdout
///   print  — reads JSON records from stdin, writes CSV to stdout
///
/// JSON contract (parse output / print input):
///   { "records": [ ["field1", "field2", ...], ... ], "headers": ["col1", ...] }
///
/// Field flags:
///   --delimiter <char>     field delimiter (default: ',')
///   --quote <char>         quote character (default: '"')
///   --no-quote             disable quoting
///   --escape <char>        escape character
///   --comment <char>       comment marker
///   --record-separator <s> record separator string
///   --null-string <s>      null string representation
///   --skip-header          skip header record when parsing
///   --header               treat first record as header (parse)

use std::process;
use serde::{Deserialize, Serialize};
use serde_json;

#[derive(Serialize, Deserialize, Debug)]
struct CsvJson {
    #[serde(default)]
    records: Vec<Vec<Option<String>>>,
    #[serde(default)]
    headers: Option<Vec<String>>,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: csv_tool <parse|print> [options]");
        process::exit(1);
    }

    let subcommand = &args[1];
    match subcommand.as_str() {
        "parse" => {
            if let Err(e) = run_parse(&args[2..]) {
                eprintln!("parse error: {}", e);
                process::exit(1);
            }
        }
        "print" => {
            if let Err(e) = run_print(&args[2..]) {
                eprintln!("print error: {}", e);
                process::exit(1);
            }
        }
        other => {
            eprintln!("Unknown subcommand: {}", other);
            eprintln!("Usage: csv_tool <parse|print> [options]");
            process::exit(1);
        }
    }
}

fn run_parse(_flags: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    // TODO (integration task): wire format flags, call CsvParser, emit JSON
    let output = CsvJson {
        records: vec![],
        headers: None,
    };
    println!("{}", serde_json::to_string(&output)?);
    Ok(())
}

fn run_print(_flags: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    // TODO (integration task): read JSON from stdin, call CsvPrinter, emit CSV
    let _input: CsvJson = serde_json::from_reader(std::io::stdin())?;
    Ok(())
}
