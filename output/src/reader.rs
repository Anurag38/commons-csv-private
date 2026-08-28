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
    /// Number of EOLs read so far (CR, LF, CRLF each count as 1).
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

    /// Returns the current line number, accounting for whether we're at EOL.
    /// Matches Java's `getCurrentLineNumber()`.
    pub fn current_line_number(&self) -> i64 {
        // If last char is CR, LF, UNDEFINED, or END_OF_STREAM, the counter is accurate.
        if self.last_char == CR as i32
            || self.last_char == LF as i32
            || self.last_char == UNDEFINED
            || self.last_char == END_OF_STREAM
        {
            self.lines_read
        } else {
            self.lines_read + 1
        }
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

    /// Reads the next character from underlying stream (raw, no lookahead).
    fn read_raw(&mut self) -> io::Result<i32> {
        let mut buf = [0u8; 1];
        // We need to read UTF-8 chars. Since Java used Reader (char-at-a-time),
        // and CSV is typically ASCII-compatible, we read byte-by-byte for ASCII,
        // but properly handle multi-byte UTF-8.
        // For simplicity and correctness, use fill_buf + consume pattern.
        loop {
            let available = self.inner.fill_buf()?;
            if available.is_empty() {
                return Ok(END_OF_STREAM);
            }
            // Try to decode a UTF-8 character
            let first = available[0];
            let char_len = utf8_char_width(first);
            if available.len() < char_len {
                // Need more bytes, but they should come in one fill_buf call for BufReader
                // Try reading into a temp buffer
                let mut tmp = vec![0u8; char_len];
                tmp[0] = first;
                self.inner.consume(1);
                self.inner.read_exact(&mut tmp[1..])?;
                // Decode
                match std::str::from_utf8(&tmp) {
                    Ok(s) => {
                        let ch = s.chars().next().unwrap();
                        return Ok(ch as i32);
                    }
                    Err(_) => {
                        // Invalid UTF-8; return the raw byte as char
                        return Ok(first as i32);
                    }
                }
            } else {
                let bytes = &available[..char_len];
                let ch = match std::str::from_utf8(bytes) {
                    Ok(s) => s.chars().next().unwrap() as i32,
                    Err(_) => first as i32,
                };
                self.inner.consume(char_len);
                return Ok(ch);
            }
        }
    }

    /// Reads the next character, returning it as `i32` (`END_OF_STREAM` at EOF).
    /// Updates position, eol counter, and last_char.
    pub fn read(&mut self) -> io::Result<i32> {
        let current = if self.lookahead_valid {
            self.lookahead_valid = false;
            self.lookahead
        } else {
            self.read_raw()?
        };

        // EOL counting: matches Java single-char read()
        // CR counts as EOL; LF counts as EOL only if last_char was not CR
        if current == CR as i32 || (current == LF as i32 && self.last_char != CR as i32) {
            self.lines_read += 1;
        }

        self.last_char = current;
        self.position += 1;
        Ok(current)
    }

    /// Peeks at the next character without consuming it.
    /// Returns `END_OF_STREAM` at EOF. Does not affect position or eol counter.
    pub fn peek(&mut self) -> io::Result<i32> {
        if !self.lookahead_valid {
            self.lookahead = self.read_raw()?;
            self.lookahead_valid = true;
        }
        Ok(self.lookahead)
    }

    /// Reads a line of text (not including line terminator), or `None` at EOF.
    /// Sets last_char to LF after reading a line, END_OF_STREAM at EOF.
    /// Increments line counter by 1.
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        // If there's a lookahead, we need to handle it carefully.
        // Build the line char by char since we manage position/eol ourselves.
        // Actually, for simplicity, mimic Java's readLine which skips the terminator.
        let mut result = String::new();

        // First consume any lookahead
        if self.lookahead_valid {
            let ch = self.lookahead;
            self.lookahead_valid = false;
            if ch == END_OF_STREAM {
                self.last_char = END_OF_STREAM;
                return Ok(None);
            }
            let c = char::from_u32(ch as u32).unwrap_or('\0');
            if c == '\r' {
                // EOL: consume possible LF
                self.position += 1;
                // peek next for \n
                let next = self.read_raw()?;
                if next == LF as i32 {
                    self.position += 1;
                }
                self.lines_read += 1;
                self.last_char = LF as i32;
                return Ok(Some(result));
            } else if c == '\n' {
                self.position += 1;
                self.lines_read += 1;
                self.last_char = LF as i32;
                return Ok(Some(result));
            } else {
                self.position += 1;
                result.push(c);
            }
        }

        // Read chars until EOL or EOF
        loop {
            let ch = self.read_raw()?;
            if ch == END_OF_STREAM {
                if result.is_empty() {
                    self.last_char = END_OF_STREAM;
                    return Ok(None);
                } else {
                    self.last_char = END_OF_STREAM;
                    // No EOL at end - don't increment lines_read (Java readLine does increment)
                    // Actually Java's readLine() calls super.readLine() which does consume the line
                    // and the eolCounter++ is done explicitly in the override.
                    self.lines_read += 1;
                    self.last_char = LF as i32;
                    return Ok(Some(result));
                }
            }
            self.position += 1;
            let c = char::from_u32(ch as u32).unwrap_or('\0');
            if c == '\r' {
                // Consume optional \n
                let next = self.read_raw()?;
                if next == LF as i32 {
                    self.position += 1;
                }
                self.lines_read += 1;
                self.last_char = LF as i32;
                return Ok(Some(result));
            } else if c == '\n' {
                self.lines_read += 1;
                self.last_char = LF as i32;
                return Ok(Some(result));
            } else {
                result.push(c);
            }
        }
    }

    /// Closes this reader.
    pub fn close(&mut self) -> io::Result<()> {
        self.closed = true;
        self.last_char = END_OF_STREAM;
        Ok(())
    }
}

fn utf8_char_width(first_byte: u8) -> usize {
    if first_byte < 0x80 {
        1
    } else if first_byte < 0xE0 {
        2
    } else if first_byte < 0xF0 {
        3
    } else {
        4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reader(s: &str) -> ExtendedBufferedReader<&[u8]> {
        ExtendedBufferedReader::new(s.as_bytes())
    }

    #[test]
    fn test_read_basic() {
        let mut r = reader("ab");
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), END_OF_STREAM);
    }

    #[test]
    fn test_position() {
        let mut r = reader("abc");
        assert_eq!(r.position(), 0);
        r.read().unwrap();
        assert_eq!(r.position(), 1);
        r.read().unwrap();
        assert_eq!(r.position(), 2);
    }

    #[test]
    fn test_eol_counting_lf() {
        let mut r = reader("a\nb");
        r.read().unwrap(); // a
        r.read().unwrap(); // \n  -> lines_read = 1
        assert_eq!(r.lines_read, 1);
    }

    #[test]
    fn test_eol_counting_cr() {
        let mut r = reader("a\rb");
        r.read().unwrap(); // a
        r.read().unwrap(); // \r -> lines_read = 1
        assert_eq!(r.lines_read, 1);
    }

    #[test]
    fn test_eol_counting_crlf() {
        let mut r = reader("a\r\nb");
        r.read().unwrap(); // a
        r.read().unwrap(); // \r -> lines_read = 1
        r.read().unwrap(); // \n -> last_char was CR so NOT incremented
        assert_eq!(r.lines_read, 1);
    }

    #[test]
    fn test_peek() {
        let mut r = reader("ab");
        assert_eq!(r.peek().unwrap(), 'a' as i32);
        assert_eq!(r.peek().unwrap(), 'a' as i32); // still 'a'
        assert_eq!(r.position(), 0); // not consumed
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.position(), 1);
    }

    #[test]
    fn test_current_line_number() {
        let mut r = reader("a\nb");
        assert_eq!(r.current_line_number(), 0); // UNDEFINED -> lines_read=0
        r.read().unwrap(); // a
        assert_eq!(r.current_line_number(), 1); // mid-line: 0+1
        r.read().unwrap(); // \n -> lines_read=1
        assert_eq!(r.current_line_number(), 1); // at EOL: lines_read
        r.read().unwrap(); // b
        assert_eq!(r.current_line_number(), 2); // mid-line: 1+1
    }

    #[test]
    fn test_read_line() {
        let mut r = reader("hello\nworld");
        let line = r.read_line().unwrap();
        assert_eq!(line, Some("hello".to_string()));
        assert_eq!(r.last_char(), LF as i32);
        let line2 = r.read_line().unwrap();
        assert_eq!(line2, Some("world".to_string()));
        let line3 = r.read_line().unwrap();
        assert_eq!(line3, None);
    }

    #[test]
    fn test_last_char() {
        let mut r = reader("a");
        assert_eq!(r.last_char(), UNDEFINED);
        r.read().unwrap();
        assert_eq!(r.last_char(), 'a' as i32);
        r.read().unwrap(); // EOF
        assert_eq!(r.last_char(), END_OF_STREAM);
    }
}
