use std::io::{self, BufRead};

use crate::constants::{CR, END_OF_STREAM, LF, UNDEFINED};
use crate::error::Result;

/// A buffered reader that tracks character position and supports one-char lookahead.
///
/// Mirrors Java's `org.apache.commons.csv.ExtendedBufferedReader`.
///
/// Java operates on UTF-16 code units (int chars); this port operates on Rust `char`
/// (Unicode scalar values) from a UTF-8 source. For ASCII/BMP input (the test corpus)
/// the behaviour is identical. Position counts Unicode scalar values read (not bytes).
/// CRLF counts as ONE end-of-line, matching the Java implementation.
pub struct ExtendedBufferedReader<R: BufRead> {
    inner: R,
    /// The last character read as i32 sentinel (END_OF_STREAM=-1 / UNDEFINED=-2 / char codepoint).
    last_char: i32,
    /// Running count of characters (Unicode scalar values) read.
    position: u64,
    /// Count of EOLs (CR / LF / CRLF) seen so far.
    eol_counter: u64,
    /// Whether the underlying reader is closed.
    closed: bool,
}

impl<R: BufRead> ExtendedBufferedReader<R> {
    /// Create a new `ExtendedBufferedReader` wrapping `inner`.
    pub fn new(inner: R) -> Self {
        ExtendedBufferedReader {
            inner,
            last_char: UNDEFINED,
            position: 0,
            eol_counter: 0,
            closed: false,
        }
    }

    /// Read the next character, returning `END_OF_STREAM` (-1) at EOF.
    /// Mirrors Java's `read()`.
    pub fn read(&mut self) -> Result<i32> {
        let current = self.read_char()?;
        // Mirrors Java: eol_counter++ on CR, or LF when lastChar != CR
        if current == CR as i32 || (current == LF as i32 && self.last_char != CR as i32) {
            self.eol_counter += 1;
        }
        self.last_char = current;
        // Java counts UTF-16 code units; astral chars (codepoint >= 0x10000) need 2 units.
        self.position += if current >= 0x10000 { 2 } else { 1 };
        Ok(self.last_char)
    }

    /// Peek at the next character without consuming it or changing any state.
    /// Mirrors Java's `lookAhead()`.
    pub fn look_ahead(&mut self) -> Result<i32> {
        // Fill buffer and peek at the first byte/char without consuming
        let buf = self.inner.fill_buf().map_err(crate::error::CsvError::Io)?;
        if buf.is_empty() {
            return Ok(END_OF_STREAM);
        }
        // Decode first UTF-8 char from the buffer
        let s = std::str::from_utf8(buf).map_err(|e| {
            crate::error::CsvError::Io(io::Error::new(io::ErrorKind::InvalidData, e))
        })?;
        match s.chars().next() {
            Some(c) => Ok(c as i32),
            None => Ok(END_OF_STREAM),
        }
    }

    /// Read a line of text (without the line terminator).
    /// Sets last_char to END_OF_STREAM at EOF, otherwise to LF.
    /// Increments eol_counter.
    /// Mirrors Java's `readLine()`.
    pub fn read_line(&mut self) -> Result<Option<String>> {
        let mut line = String::new();
        let n = self.inner.read_line(&mut line).map_err(crate::error::CsvError::Io)?;
        if n == 0 {
            // EOF
            self.last_char = END_OF_STREAM;
            return Ok(None);
        }
        // NOTE: Java's ExtendedBufferedReader.readLine() does NOT update position,
        // because position is only incremented in read() (char-by-char). We match that here.
        // (Comment lines are read via readLine() and thus not counted in position.)

        // Strip line terminators and count them
        if line.ends_with("\r\n") {
            line.truncate(line.len() - 2);
            self.eol_counter += 1;
        } else if line.ends_with('\n') {
            line.truncate(line.len() - 1);
            self.eol_counter += 1;
        } else if line.ends_with('\r') {
            line.truncate(line.len() - 1);
            self.eol_counter += 1;
        } else {
            // Last line with no terminator — still treat as a line
            self.eol_counter += 1;
        }

        self.last_char = LF as i32; // needed for detecting start of line

        Ok(Some(line))
    }

    /// Return the last character read as i32 sentinel.
    pub fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Return the current character position (count of scalar values consumed).
    pub fn get_position(&self) -> u64 {
        self.position
    }

    /// Return the current line number.
    /// Mirrors Java's `getCurrentLineNumber()`: returns eol_counter when at EOL/EOF/UNDEFINED,
    /// otherwise eol_counter + 1.
    pub fn get_current_line_number(&self) -> u64 {
        if self.last_char == CR as i32
            || self.last_char == LF as i32
            || self.last_char == UNDEFINED
            || self.last_char == END_OF_STREAM
        {
            self.eol_counter
        } else {
            self.eol_counter + 1
        }
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn close(&mut self) {
        self.closed = true;
        self.last_char = END_OF_STREAM;
    }

    // --- private helpers ---

    /// Read one char from the underlying BufRead, returning END_OF_STREAM at EOF.
    fn read_char(&mut self) -> Result<i32> {
        // We need to decode one UTF-8 scalar from the buffered reader.
        // Strategy: read bytes one at a time until we have a valid UTF-8 char.
        let mut buf = [0u8; 4];
        let first = {
            let fb = self.inner.fill_buf().map_err(crate::error::CsvError::Io)?;
            if fb.is_empty() {
                return Ok(END_OF_STREAM);
            }
            fb[0]
        };
        self.inner.consume(1);
        buf[0] = first;

        // Determine how many continuation bytes we need
        let width = utf8_char_width(first);
        if width == 0 {
            // Invalid UTF-8 byte; return as-is (rare, non-test-corpus path)
            return Ok(first as i32);
        }
        for i in 1..width {
            let b = {
                let fb = self.inner.fill_buf().map_err(crate::error::CsvError::Io)?;
                if fb.is_empty() {
                    return Ok(END_OF_STREAM);
                }
                fb[0]
            };
            self.inner.consume(1);
            buf[i] = b;
        }

        match std::str::from_utf8(&buf[..width]) {
            Ok(s) => Ok(s.chars().next().unwrap() as i32),
            Err(_) => Ok(buf[0] as i32),
        }
    }
}

/// Returns the expected byte-width of a UTF-8 character given its first byte.
fn utf8_char_width(b: u8) -> usize {
    if b < 0x80 {
        1
    } else if b < 0xC0 {
        // Continuation byte — shouldn't be first; treat as 1
        1
    } else if b < 0xE0 {
        2
    } else if b < 0xF0 {
        3
    } else {
        4
    }
}
