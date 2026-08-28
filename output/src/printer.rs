// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! CSV printer — writes values and records to a `Write` output.
//!
//! Ported from `org.apache.commons.csv.CSVPrinter`.

use std::io::{self, Write};
use crate::format::CSVFormat;
use crate::Result;

/// Prints values in a CSV format to a `Write` output.
pub struct CSVPrinter<W: Write> {
    out: W,
    format: CSVFormat,
    new_record: bool,
}

impl<W: Write> CSVPrinter<W> {
    /// Creates a new `CSVPrinter` writing to `out` with the given `format`.
    ///
    /// If the format has header comments or a header, they are written immediately.
    pub fn new(out: W, format: CSVFormat) -> Result<CSVPrinter<W>> {
        let mut printer = CSVPrinter {
            out,
            format,
            new_record: true,
        };
        // Print header comments first
        if let Some(comments) = printer.format.get_header_comments().map(|c| c.to_vec()) {
            for line in &comments {
                printer.print_comment(line).map_err(crate::CsvError::Io)?;
            }
        }
        // Print header record unless skip_header_record
        if !printer.format.get_skip_header_record() {
            if let Some(header) = printer.format.get_header().map(|h| h.to_vec()) {
                let refs: Vec<&str> = header.iter().map(|s| s.as_str()).collect();
                printer.print_record(&refs).map_err(crate::CsvError::Io)?;
            }
        }
        Ok(printer)
    }

    // -----------------------------------------------------------------------
    // Lifecycle
    // -----------------------------------------------------------------------

    /// Closes this printer, flushing first.
    pub fn close(&mut self) -> io::Result<()> {
        self.close_with_flush(false)
    }

    /// Closes this printer, flushing if `flush` is `true`.
    pub fn close_with_flush(&mut self, flush: bool) -> io::Result<()> {
        if flush || self.format.get_auto_flush() {
            self.out.flush()?;
        }
        // Rust's Write doesn't have a close concept; flush if needed
        Ok(())
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }

    /// Returns a reference to the underlying writer.
    pub fn out(&self) -> &W {
        &self.out
    }

    // -----------------------------------------------------------------------
    // Printing
    // -----------------------------------------------------------------------

    /// Prints a single value, quoting as required by the format.
    pub fn print(&mut self, value: &str) -> io::Result<()> {
        self.format.print_value(value, &mut self.out, self.new_record)?;
        self.new_record = false;
        Ok(())
    }

    /// Prints a comment line.
    ///
    /// Only valid if the format has a comment marker set.
    pub fn print_comment(&mut self, comment: &str) -> io::Result<()> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        if !self.new_record {
            self.println()?;
        }
        let marker = self.format.get_comment_marker().unwrap();
        write!(self.out, "{} ", marker)?;
        let bytes = comment.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let c = bytes[i] as char;
            match c {
                '\r' => {
                    // Check for CRLF
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                        i += 1;
                    }
                    self.println()?;
                    let marker = self.format.get_comment_marker().unwrap();
                    write!(self.out, "{} ", marker)?;
                }
                '\n' => {
                    self.println()?;
                    let marker = self.format.get_comment_marker().unwrap();
                    write!(self.out, "{} ", marker)?;
                }
                _ => {
                    write!(self.out, "{}", c)?;
                }
            }
            i += 1;
        }
        self.println()?;
        Ok(())
    }

    /// Prints a record separator (end of the current record).
    pub fn println(&mut self) -> io::Result<()> {
        self.format.println(&mut self.out)?;
        self.new_record = true;
        Ok(())
    }

    /// Prints an `Iterable` of values as a single record followed by a record separator.
    pub fn print_record_iter<'a>(&mut self, values: impl IntoIterator<Item = &'a str>) -> io::Result<()> {
        for value in values {
            self.print(value)?;
        }
        self.println()?;
        Ok(())
    }

    /// Prints a slice of values as a single record followed by a record separator.
    pub fn print_record(&mut self, values: &[&str]) -> io::Result<()> {
        self.format.print_record(&mut self.out, values)?;
        self.new_record = true;
        Ok(())
    }

    /// Prints multiple records from an iterable of iterables.
    pub fn print_records<'a, I, J>(&mut self, records: I) -> io::Result<()>
    where
        I: IntoIterator<Item = J>,
        J: IntoIterator<Item = &'a str>,
    {
        for record in records {
            self.print_record_iter(record)?;
        }
        Ok(())
    }
}
