// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! CSV lexer — tokenizes a character stream according to a `CSVFormat`.
//!
//! Ported from `org.apache.commons.csv.Lexer`.

use std::io::{self, Read};
use crate::format::CSVFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::Token;
use crate::Result;

/// Lexer that reads tokens from an `ExtendedBufferedReader` according to a `CSVFormat`.
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    format: CSVFormat,
    /// Whether the first token on the current line has been emitted.
    first_token: bool,
}

impl<R: Read> Lexer<R> {
    /// Creates a new `Lexer` reading from `reader` with `format`.
    pub fn new(format: CSVFormat, reader: ExtendedBufferedReader<R>) -> Self {
        Lexer {
            reader,
            format,
            first_token: true,
        }
    }

    /// Returns the current character position in the underlying reader.
    pub fn char_position(&self) -> i64 {
        self.reader.position()
    }

    /// Returns the current line number in the underlying reader.
    pub fn current_line_number(&self) -> i64 {
        self.reader.current_line_number()
    }

    /// Returns the first end-of-line sequence encountered, or `None`.
    pub fn first_eol(&self) -> Option<&str> {
        self.reader.first_eol()
    }

    /// Returns whether the underlying reader is closed.
    pub fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    /// Reads the next token into `token`, resetting it first.
    ///
    /// Returns a reference to the filled token.
    pub fn next_token(&mut self, token: &mut Token) -> Result<()> {
        unimplemented!()
    }

    /// Closes the underlying reader.
    pub fn close(&mut self) -> io::Result<()> {
        self.reader.close()
    }
}
