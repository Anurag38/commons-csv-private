// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! Extended buffered reader with lookahead, position tracking, and EOL counting.
//!
//! Ported from `org.apache.commons.csv.ExtendedBufferedReader`.

use std::io::{self, BufRead, BufReader, Read};
use crate::constants::{CR, LF, END_OF_STREAM, UNDEFINED};

/// An extended buffered reader that tracks character position, line numbers,
/// and supports one-character lookahead.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    /// The last character read (or UNDEFINED if not yet read, END_OF_STREAM at EOF).
    last_char: i32,
    /// Lookahead character (or UNDEFINED if not peeked).
    lookahead: i32,
    /// Whether lookahead has a buffered char.
    lookahead_valid: bool,
    /// Current character position (0-based byte offset of the next char to read).
    position: i64,
    /// Number of lines read so far.
    lines_read: i64,
    /// Whether the stream is closed.
    closed: bool,
    /// The first end-of-line sequence encountered, if any.
    first_eol: Option<String>,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Creates a new `ExtendedBufferedReader` wrapping the given reader.
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: UNDEFINED,
            lookahead: UNDEFINED,
            lookahead_valid: false,
            position: 0,
            lines_read: 0,
            closed: false,
            first_eol: None,
        }
    }

    /// Returns the current character position (number of chars read so far).
    pub fn position(&self) -> i64 {
        self.position
    }

    /// Returns the number of lines read so far.
    pub fn current_line_number(&self) -> i64 {
        self.lines_read
    }

    /// Returns the last character read as an `i32`, or `END_OF_STREAM` at EOF,
    /// or `UNDEFINED` before any read.
    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the first end-of-line sequence encountered, or `None`.
    pub fn first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Returns whether this reader has been closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Reads the next character, returning it as `i32` (`END_OF_STREAM` at EOF).
    pub fn read(&mut self) -> io::Result<i32> {
        unimplemented!()
    }

    /// Peeks at the next character without consuming it.
    /// Returns `END_OF_STREAM` at EOF.
    pub fn peek(&mut self) -> io::Result<i32> {
        unimplemented!()
    }

    /// Reads a line of text (not including line terminator), or `None` at EOF.
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        unimplemented!()
    }

    /// Closes this reader.
    pub fn close(&mut self) -> io::Result<()> {
        self.closed = true;
        Ok(())
    }
}
