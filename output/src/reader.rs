use std::io::{self, BufRead, BufReader, Read};
use crate::constants;

/// A buffered reader that tracks line numbers and supports lookahead.
/// Ported from ExtendedBufferedReader.java.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    last_char: i32,
    current_line: i64,
    position: i64,
}

impl<R: Read> ExtendedBufferedReader<R> {
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: constants::UNDEFINED,
            current_line: 0,
            position: 0,
        }
    }

    /// Returns the last character read, or UNDEFINED if none.
    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number (0-based).
    pub fn current_line_number(&self) -> i64 {
        self.current_line
    }

    /// Returns the current character position.
    pub fn position(&self) -> i64 {
        self.position
    }

    /// Read a single character, returning EOF (-1) at end-of-file.
    pub fn read(&mut self) -> io::Result<i32> {
        unimplemented!("ExtendedBufferedReader::read — implemented by t-reader")
    }

    /// Look ahead one character without consuming it. Returns EOF at end.
    pub fn peek(&mut self) -> io::Result<i32> {
        unimplemented!("ExtendedBufferedReader::peek — implemented by t-reader")
    }

    /// Read a full line (without line terminator), or None at EOF.
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        unimplemented!("ExtendedBufferedReader::read_line — implemented by t-reader")
    }

    /// Returns true if the stream is at end-of-file.
    pub fn is_eof(&mut self) -> io::Result<bool> {
        unimplemented!("ExtendedBufferedReader::is_eof — implemented by t-reader")
    }
}

impl<R: Read> Drop for ExtendedBufferedReader<R> {
    fn drop(&mut self) {
        // nothing special needed
    }
}
