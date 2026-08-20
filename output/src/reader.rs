// Port of ExtendedBufferedReader.java

use std::collections::VecDeque;
use std::io::{self, Read};

use crate::constants::{CR, LF, UNDEFINED};

/// EOF sentinel (matches Java IOUtils.EOF = -1)
pub const EOF: i32 = -1;

/// A buffered character reader with lookahead, line-number tracking, and mark/reset.
/// Port of org.apache.commons.csv.ExtendedBufferedReader.
pub struct ExtendedBufferedReader {
    /// The underlying reader (boxed)
    inner: Box<dyn Read>,
    /// Lookahead queue for peek operations
    lookahead: VecDeque<i32>,
    /// Last character returned by read()
    last_char: i32,
    last_char_mark: i32,
    /// Number of EOLs seen
    line_number: i64,
    line_number_mark: i64,
    /// Character position
    position: i64,
    position_mark: i64,
    /// Whether closed
    closed: bool,
    /// Byte buffer for UTF-8 decoding
    byte_buf: Vec<u8>,
}

impl ExtendedBufferedReader {
    /// Construct from any Read impl (reads as UTF-8).
    pub fn new<R: Read + 'static>(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: Box::new(reader),
            lookahead: VecDeque::new(),
            last_char: UNDEFINED,
            last_char_mark: UNDEFINED,
            line_number: 0,
            line_number_mark: 0,
            position: 0,
            position_mark: 0,
            closed: false,
            byte_buf: Vec::with_capacity(8192),
        }
    }

    /// Construct from a string (for testing).
    pub fn from_str(s: &str) -> Self {
        let bytes = s.as_bytes().to_vec();
        Self::new(io::Cursor::new(bytes))
    }

    /// Returns the last character read (UNDEFINED=-2 initially, EOF=-1).
    pub fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns current line number. Adds 1 if currently mid-line.
    pub fn get_line_number(&self) -> i64 {
        if self.last_char == CR as i32
            || self.last_char == LF as i32
            || self.last_char == UNDEFINED
            || self.last_char == EOF
        {
            self.line_number
        } else {
            self.line_number + 1
        }
    }

    /// Returns character position (number of chars consumed by read()).
    pub fn get_position(&self) -> i64 {
        self.position
    }

    /// Returns bytes read (OUT OF SCOPE - always 0).
    pub fn get_bytes_read(&self) -> i64 {
        0
    }

    /// Returns true if closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Read one character, returning EOF (-1) at end of stream.
    pub fn read(&mut self) -> io::Result<i32> {
        let current = self.read_raw()?;
        self.update_line_number(current);
        self.last_char = current;
        self.position += 1;
        Ok(current)
    }

    /// Peek at the next character without consuming it.
    pub fn peek(&mut self) -> io::Result<i32> {
        let ch = self.read_raw()?;
        self.lookahead.push_front(ch);
        Ok(ch)
    }

    /// Peek into a buffer (fills buf with upcoming chars, does not consume).
    pub fn peek_buf(&mut self, buf: &mut [char]) -> io::Result<()> {
        // Read into lookahead if needed
        let needed = buf.len();
        let mut peeked = Vec::with_capacity(needed);
        for _ in 0..needed {
            let ch = self.read_raw()?;
            peeked.push(ch);
        }
        // Put them back in order
        for &ch in peeked.iter().rev() {
            self.lookahead.push_front(ch);
        }
        for (i, ch) in peeked.iter().enumerate() {
            if i < buf.len() {
                if *ch == EOF {
                    buf[i] = '\0';
                } else {
                    buf[i] = char::from_u32(*ch as u32).unwrap_or('\0');
                }
            }
        }
        Ok(())
    }

    /// Read into a char buffer. Returns number of chars read or EOF (-1).
    pub fn read_buf(&mut self, buf: &mut [char], offset: usize, length: usize) -> io::Result<i32> {
        if length == 0 {
            return Ok(0);
        }
        let mut count = 0usize;
        for i in 0..length {
            let ch = self.read_raw()?;
            if ch == EOF {
                if count == 0 {
                    return Ok(EOF);
                }
                break;
            }
            self.update_line_number_bulk(ch, count, buf, offset);
            buf[offset + i] = char::from_u32(ch as u32).unwrap_or('\0');
            count += 1;
        }
        if count > 0 {
            self.last_char = buf[offset + count - 1] as i32;
        } else {
            self.last_char = EOF;
        }
        self.position += count as i64;
        Ok(count as i32)
    }

    /// Read a line (for comment handling). Returns None at EOF.
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let mut buffer = String::new();
        loop {
            let current = self.read()?;
            if current == CR as i32 {
                if self.peek()? == LF as i32 {
                    self.read()?;
                }
                break;
            }
            if current == EOF || current == LF as i32 || current == CR as i32 {
                break;
            }
            buffer.push(char::from_u32(current as u32).unwrap_or('\0'));
        }
        Ok(Some(buffer))
    }

    /// Mark the current position. read_ahead_limit is ignored (we buffer in RAM).
    pub fn mark(&mut self) {
        self.line_number_mark = self.line_number;
        self.last_char_mark = self.last_char;
        self.position_mark = self.position;
        // We don't support actual underlying mark/reset in this impl
        // (the Lexer does not use mark/reset in the ported code)
    }

    /// Reset to the last mark.
    pub fn reset(&mut self) {
        self.line_number = self.line_number_mark;
        self.last_char = self.last_char_mark;
        self.position = self.position_mark;
    }

    /// Close the reader.
    pub fn close(&mut self) {
        self.last_char = EOF;
        self.closed = true;
    }

    // --- Private helpers ---

    /// Read one raw char from lookahead or underlying stream.
    fn read_raw(&mut self) -> io::Result<i32> {
        if let Some(ch) = self.lookahead.pop_front() {
            return Ok(ch);
        }
        self.read_from_inner()
    }

    /// Read one char from the underlying byte stream (UTF-8 decode).
    fn read_from_inner(&mut self) -> io::Result<i32> {
        // Read bytes until we can decode one char
        let mut byte = [0u8; 1];
        loop {
            match self.inner.read(&mut byte) {
                Ok(0) => return Ok(EOF),
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(EOF),
                Err(e) => return Err(e),
            }
            self.byte_buf.push(byte[0]);
            // Try to decode
            match std::str::from_utf8(&self.byte_buf) {
                Ok(s) => {
                    let ch = s.chars().next().unwrap();
                    self.byte_buf.clear();
                    return Ok(ch as i32);
                }
                Err(e) if e.error_len().is_none() => {
                    // Incomplete sequence, keep reading
                    continue;
                }
                Err(_) => {
                    // Invalid UTF-8: return replacement char
                    self.byte_buf.clear();
                    return Ok('\u{FFFD}' as i32);
                }
            }
        }
    }

    fn update_line_number(&mut self, current: i32) {
        if current == CR as i32
            || (current == LF as i32 && self.last_char != CR as i32)
            || (current == EOF
                && self.last_char != CR as i32
                && self.last_char != LF as i32
                && self.last_char != EOF)
        {
            self.line_number += 1;
        }
    }

    fn update_line_number_bulk(&mut self, ch: i32, idx: usize, buf: &[char], offset: usize) {
        let prev = if idx == 0 {
            self.last_char
        } else {
            buf[offset + idx - 1] as i32
        };
        if ch == LF as i32 {
            if prev != CR as i32 {
                self.line_number += 1;
            }
        } else if ch == CR as i32 {
            self.line_number += 1;
        }
    }
}
