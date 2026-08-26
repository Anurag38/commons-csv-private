//! Performance benchmark for the Apache Commons CSV → Rust port.
//!
//! Protocol (matches RefBench.java):
//!   Usage: csvbench <corpus.txt> <iterations> <warmups>
//!   Reads the corpus as ISO-8859-1 (Latin-1: bytes → chars 1:1) into a String
//!   OUTSIDE the timing loop, then for iters+warmups iterations parses the whole
//!   String in-process with the DEFAULT format, counting records and summed size().
//!   Times each iteration; discards the first <warmups>; prints:
//!     median_ms=<int> records=<n> fields=<n>

use std::env;
use std::fs;
use std::io;
use std::time::Instant;

use commons_csv::{CSVFormat, CSVParser};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: csvbench <corpus.txt> [iters] [warmups]");
        std::process::exit(1);
    }

    let corpus_path = &args[1];
    let iters: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(5);
    let warmups: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2);

    // Read corpus bytes outside timing loop (ISO-8859-1: each byte is a codepoint 0-255)
    let raw: Vec<u8> = match fs::read(corpus_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Failed to read corpus: {}", e);
            std::process::exit(1);
        }
    };

    let format = CSVFormat::default_format();

    let mut records_count: u64 = 0;
    let mut fields_count: u64 = 0;
    let mut times: Vec<u128> = Vec::with_capacity(iters);

    for it in 0..(iters + warmups) {
        let mut r: u64 = 0;
        let mut f: u64 = 0;

        let t0 = Instant::now();
        {
            // Use raw bytes with ISO-8859-1 charset — avoids UTF-8 round-trip
            let cursor = io::Cursor::new(raw.clone());
            let mut parser = CSVParser::builder()
                .set_format(format.clone())
                .set_reader(cursor)
                .set_charset("ISO-8859-1")
                .get()
                .expect("Failed to create parser");

            for record_result in parser.records() {
                let record = record_result.expect("Parse error");
                r += 1;
                f += record.size() as u64;
            }
        }
        let elapsed_ms = t0.elapsed().as_millis();

        if it >= warmups {
            times.push(elapsed_ms);
        }
        records_count = r;
        fields_count = f;
    }

    times.sort_unstable();
    let median = times[times.len() / 2];

    println!("median_ms={} records={} fields={}", median, records_count, fields_count);
}
