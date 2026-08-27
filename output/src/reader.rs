use std::io::{self, BufRead, BufReader, Read};
use crate::error::CsvError;

/// Analog of Java's ExtendedBufferedReader.
///
/// A buffered reader that tracks line numbers and supports a single-character
/// lookahead (peek), as well as recording the last character read.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    /// Last character read (or UNDEFINED).
    last_char: i32,
    /// Current line number (1-based after first newline).
    line_number: u64,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Creates a new ExtendedBufferedReader wrapping the given reader.
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: crate::constants::UNDEFINED,
            line_number: 0,
        }
    }

    /// Returns the current line number.
    pub fn line_number(&self) -> u64 {
        self.line_number
    }

    /// Returns the last character read, or UNDEFINED if none has been read yet.
    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Reads the next character, returning it as an i32 (EOF = -1).
    pub fn read_char(&mut self) -> Result<i32, CsvError> {
        let mut buf = [0u8; 1];
        match self.inner.read(&mut buf) {
            Ok(0) => {
                self.last_char = -1; // EOF
                Ok(-1)
            }
            Ok(_) => {
                // Handle UTF-8 multi-byte sequences by reading a full char
                // For simplicity we decode byte-by-byte; a full implementation
                // would handle multi-byte UTF-8.
                let ch = buf[0] as i32;
                if ch == '\n' as i32 {
                    self.line_number += 1;
                }
                self.last_char = ch;
                Ok(ch)
            }
            Err(e) => Err(CsvError::Io(e)),
        }
    }

    /// Peeks at the next character without consuming it.
    pub fn peek(&mut self) -> Result<i32, CsvError> {
        let buf = self.inner.fill_buf().map_err(CsvError::Io)?;
        if buf.is_empty() {
            Ok(-1)
        } else {
            Ok(buf[0] as i32)
        }
    }

    /// Reads a full line (including newline) into `buf`. Returns the number of
    /// bytes read, or 0 at EOF.
    pub fn read_line(&mut self, buf: &mut String) -> Result<usize, CsvError> {
        let n = self.inner.read_line(buf).map_err(CsvError::Io)?;
        if n > 0 {
            self.line_number += 1;
        }
        Ok(n)
    }
}
