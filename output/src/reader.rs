use crate::error::Result;
use std::io::{BufRead, BufReader, Read};

/// Analogue of Java's ExtendedBufferedReader.
/// Provides char-level lookahead, line-number tracking, and last-char access.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    last_char: i32,
    line_number: u64,
    position: u64,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Create a new ExtendedBufferedReader wrapping the given reader.
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: crate::constants::UNDEFINED,
            line_number: 0,
            position: 0,
        }
    }

    /// Read the next character, returning EOF (-1) at end of input.
    pub fn read(&mut self) -> Result<i32> {
        unimplemented!()
    }

    /// Peek at the next character without consuming it.
    pub fn peek(&mut self) -> Result<i32> {
        unimplemented!()
    }

    /// Return the last character read (UNDEFINED if nothing read yet).
    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Return the current line number (0-based, increments after each newline).
    pub fn line_number(&self) -> u64 {
        self.line_number
    }

    /// Return the current character position (total chars consumed).
    pub fn position(&self) -> u64 {
        self.position
    }

    /// Read a line into a String, handling \n, \r, and \r\n.
    /// Returns None at EOF, Some(line) otherwise (line does NOT include the line terminator).
    pub fn read_line(&mut self) -> Result<Option<String>> {
        unimplemented!()
    }

    /// Returns true if the last read returned EOF.
    pub fn is_end_of_file(&self) -> bool {
        self.last_char == -1
    }
}
