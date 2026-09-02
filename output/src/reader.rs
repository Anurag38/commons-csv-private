// Port of ExtendedBufferedReader.java

use std::io::{self, BufRead, BufReader, Read};
use crate::constants::{CR, END_OF_STREAM, LF, UNDEFINED};

/// An extended buffered reader with lookahead, line counting, and last-char tracking.
/// Ports ExtendedBufferedReader.java.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    /// The last character returned by read() (as i32: END_OF_STREAM, UNDEFINED, or char as u32)
    last_char: i32,
    /// Count of EOL sequences (CR, LF, CRLF) seen
    eol_counter: u64,
    /// Position = number of characters read
    position: u64,
    /// Whether close() has been called
    closed: bool,
    /// Buffered lookahead character (END_OF_STREAM = none buffered, otherwise the peeked char)
    lookahead_buf: Option<i32>,
}

impl<R: Read> ExtendedBufferedReader<R> {
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: UNDEFINED,
            eol_counter: 0,
            position: 0,
            closed: false,
            lookahead_buf: None,
        }
    }

    /// Returns the last character returned by read() (UNDEFINED if nothing read yet,
    /// END_OF_STREAM if at EOF).
    pub fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number (0-based count of EOL sequences seen).
    /// Matches Java getCurrentLineNumber() semantics: returns eol_counter unconditionally.
    pub fn get_current_line_number(&self) -> u64 {
        self.eol_counter
    }

    /// Returns the number of characters read so far.
    pub fn get_position(&self) -> u64 {
        self.position
    }

    /// Returns whether close() has been called.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Reads the next character, updating last_char, eol_counter, and position.
    /// Returns END_OF_STREAM at EOF.
    pub fn read(&mut self) -> io::Result<i32> {
        let current = if let Some(la) = self.lookahead_buf.take() {
            la
        } else {
            self.read_raw_char()?
        };
        // Update EOL counter
        if current == CR as i32 || (current == LF as i32 && self.last_char != CR as i32) {
            self.eol_counter += 1;
        }
        self.last_char = current;
        self.position += 1;
        Ok(self.last_char)
    }

    /// Peeks at the next character without consuming it. Does not affect last_char or counters.
    pub fn look_ahead(&mut self) -> io::Result<i32> {
        if let Some(la) = self.lookahead_buf {
            return Ok(la);
        }
        let c = self.read_raw_char()?;
        self.lookahead_buf = Some(c);
        Ok(c)
    }

    /// Reads a line (without line terminator), returning None at EOF.
    /// Sets last_char to LF (or END_OF_STREAM at EOF) and increments eol_counter.
    /// Corresponds to Java readLine().
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        let mut line = String::new();
        // We need to handle any lookahead character first
        // Read character by character to assemble a line
        loop {
            let c = if let Some(la) = self.lookahead_buf.take() {
                la
            } else {
                self.read_raw_char()?
            };
            if c == END_OF_STREAM {
                if line.is_empty() {
                    // EOF with no content: return None
                    self.last_char = END_OF_STREAM;
                    return Ok(None);
                }
                // EOF after some content: return the line
                self.eol_counter += 1;
                self.last_char = LF as i32; // needed for detecting start of line
                return Ok(Some(line));
            }
            let ch = c as u8 as char;
            if ch == '\n' {
                // LF terminates the line
                self.eol_counter += 1;
                self.last_char = LF as i32;
                return Ok(Some(line));
            }
            if ch == '\r' {
                // CR terminates the line; peek ahead for CRLF
                let next = self.look_ahead()?;
                if next == LF as i32 {
                    // consume the LF
                    self.lookahead_buf = None;
                }
                self.eol_counter += 1;
                self.last_char = LF as i32;
                return Ok(Some(line));
            }
            line.push(ch);
        }
    }

    /// Reads one raw character from the underlying stream (bypassing lookahead buffer).
    fn read_raw_char(&mut self) -> io::Result<i32> {
        let mut buf = [0u8; 4];
        // Read one byte to determine char width
        match self.inner.read(&mut buf[..1]) {
            Ok(0) => return Ok(END_OF_STREAM),
            Ok(_) => {}
            Err(e) => return Err(e),
        }
        let first = buf[0];
        let char_len = if first < 0x80 {
            1
        } else if first < 0xE0 {
            2
        } else if first < 0xF0 {
            3
        } else {
            4
        };
        if char_len == 1 {
            return Ok(first as i32);
        }
        // Need more bytes
        let read = self.inner.read(&mut buf[1..char_len])?;
        if read < char_len - 1 {
            // Incomplete multibyte sequence: treat as replacement char
            return Ok(0xFFFD_i32);
        }
        match std::str::from_utf8(&buf[..char_len]) {
            Ok(s) => Ok(s.chars().next().unwrap() as i32),
            Err(_) => Ok(0xFFFD_i32),
        }
    }

    /// Closes the reader.
    pub fn close(&mut self) {
        self.closed = true;
        self.last_char = END_OF_STREAM;
    }
}
