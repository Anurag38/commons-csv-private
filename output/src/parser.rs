// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! CSV parser — reads `CSVRecord`s from a reader.
//!
//! Ported from `org.apache.commons.csv.CSVParser`.

use std::collections::HashMap;
use std::io::{self, Read};
use std::path::Path;
use crate::format::CSVFormat;
use crate::record::CSVRecord;
use crate::{CsvError, Result};

/// Parses CSV input into `CSVRecord`s.
///
/// Implements `Iterator<Item = Result<CSVRecord>>` for convenient iteration.
pub struct CSVParser<R: Read> {
    format: CSVFormat,
    lexer: crate::lexer::Lexer<R>,
    header_map: HashMap<String, usize>,
    header_names: Vec<String>,
    record_number: i64,
    current_record: Option<Vec<Option<String>>>,
    first_end_of_line: Option<String>,
    closed: bool,
}

impl<R: Read> CSVParser<R> {
    // -----------------------------------------------------------------------
    // Static factory methods
    // -----------------------------------------------------------------------

    /// Parses the given reader with `format`.
    pub fn parse(reader: R, format: CSVFormat) -> Result<CSVParser<R>> {
        unimplemented!()
    }

    // -----------------------------------------------------------------------
    // Constructors
    // -----------------------------------------------------------------------

    /// Creates a new `CSVParser` reading from `reader` with `format`,
    /// starting at `character_offset` with `record_number` as the initial record counter.
    pub fn new(reader: R, format: CSVFormat, character_offset: i64, record_number: i64) -> Result<CSVParser<R>> {
        unimplemented!()
    }

    // -----------------------------------------------------------------------
    // Methods
    // -----------------------------------------------------------------------

    /// Closes this parser and the underlying reader.
    pub fn close(&mut self) -> io::Result<()> {
        unimplemented!()
    }

    /// Returns the current line number in the input stream.
    pub fn current_line_number(&self) -> i64 {
        unimplemented!()
    }

    /// Returns the first end-of-line sequence seen in the input, or `None`.
    pub fn first_end_of_line(&self) -> Option<&str> {
        self.first_end_of_line.as_deref()
    }

    /// Returns the header map (header name → column index), or `None`.
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        if self.header_map.is_empty() { None } else { Some(&self.header_map) }
    }

    /// Returns the current record number (number of records returned so far).
    pub fn record_number(&self) -> i64 {
        self.record_number
    }

    /// Reads and returns all remaining records.
    pub fn records(&mut self) -> Result<Vec<CSVRecord>> {
        unimplemented!()
    }

    /// Returns `true` if this parser has been closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

impl<R: Read> Iterator for CSVParser<R> {
    type Item = Result<CSVRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        unimplemented!()
    }
}
