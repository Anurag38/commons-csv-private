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
        unimplemented!()
    }

    // -----------------------------------------------------------------------
    // Lifecycle
    // -----------------------------------------------------------------------

    /// Closes this printer, flushing first.
    pub fn close(&mut self) -> io::Result<()> {
        unimplemented!()
    }

    /// Closes this printer, flushing if `flush` is `true`.
    pub fn close_with_flush(&mut self, flush: bool) -> io::Result<()> {
        unimplemented!()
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
        unimplemented!()
    }

    /// Prints a comment line.
    ///
    /// Only valid if the format has a comment marker set.
    pub fn print_comment(&mut self, comment: &str) -> io::Result<()> {
        unimplemented!()
    }

    /// Prints a record separator (end of the current record).
    pub fn println(&mut self) -> io::Result<()> {
        unimplemented!()
    }

    /// Prints an `Iterable` of values as a single record followed by a record separator.
    pub fn print_record_iter<'a>(&mut self, values: impl IntoIterator<Item = &'a str>) -> io::Result<()> {
        unimplemented!()
    }

    /// Prints a slice of values as a single record followed by a record separator.
    pub fn print_record(&mut self, values: &[&str]) -> io::Result<()> {
        unimplemented!()
    }

    /// Prints multiple records from an iterable of iterables.
    pub fn print_records<'a, I, J>(&mut self, records: I) -> io::Result<()>
    where
        I: IntoIterator<Item = J>,
        J: IntoIterator<Item = &'a str>,
    {
        unimplemented!()
    }
}
