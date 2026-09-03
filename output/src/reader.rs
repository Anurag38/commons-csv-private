use std::collections::VecDeque;
use std::io::Read;
use std::io::BufReader;
use crate::constants::{CR, END_OF_STREAM, LF, UNDEFINED};
use crate::error::CsvError;

/// Wraps a `Read` source with 1-character lookahead and line-counting,
/// mirroring Java's `ExtendedBufferedReader`.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    /// Last character read (sentinel: UNDEFINED=-2, END_OF_STREAM=-1, or char as i32).
    last_char: i32,
    /// EOL counter — incremented on each CR, or LF when previous char was not CR.
    eol_counter: u64,
    /// Position — number of characters read so far.
    position: u64,
    /// Whether the reader has been closed.
    closed: bool,
    /// 1-char pushback buffer for lookAhead (None = no pushback).
    pushback: Option<i32>,
    /// Byte-level pushback for partial/invalid UTF-8 sequences.
    byte_pushback: VecDeque<u8>,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Creates a new `ExtendedBufferedReader` wrapping the given reader.
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: UNDEFINED,
            eol_counter: 0,
            position: 0,
            closed: false,
            pushback: None,
            byte_pushback: VecDeque::new(),
        }
    }

    /// Reads a single character, returning it as `i32`.
    /// Returns `END_OF_STREAM` (-1) at EOF.
    pub fn read(&mut self) -> Result<i32, CsvError> {
        let current: i32 = if let Some(pb) = self.pushback.take() {
            pb
        } else {
            self.read_raw()?
        };
        // EOL counting: same logic as Java
        if current == CR as i32 || (current == LF as i32 && self.last_char != CR as i32) {
            self.eol_counter += 1;
        }
        self.last_char = current;
        self.position += 1;
        Ok(self.last_char)
    }

    /// Reads a byte from byte_pushback or from the underlying reader.
    fn read_byte(&mut self) -> Result<Option<u8>, CsvError> {
        if let Some(b) = self.byte_pushback.pop_front() {
            return Ok(Some(b));
        }
        let mut buf = [0u8; 1];
        match self.inner.read(&mut buf) {
            Ok(0) => Ok(None),
            Ok(_) => Ok(Some(buf[0])),
            Err(e) => Err(CsvError::Io(e)),
        }
    }

    /// Internal: read one char from the underlying BufReader (no sentinel/eol tracking).
    /// On malformed UTF-8, returns U+FFFD (0xFFFD) and never errors.
    /// Real I/O errors are propagated as CsvError::Io.
    fn read_raw(&mut self) -> Result<i32, CsvError> {
        let first = match self.read_byte()? {
            None => return Ok(END_OF_STREAM),
            Some(b) => b,
        };

        // ASCII fast path
        if first < 0x80 {
            return Ok(first as i32);
        }

        // Determine expected sequence length
        let char_len = utf8_char_width(first);
        if char_len == 0 {
            // Invalid leading byte — replace with U+FFFD, consume only this byte
            return Ok(0xFFFD_i32);
        }

        // Read continuation bytes
        let mut buf = [0u8; 4];
        buf[0] = first;
        let mut read = 1usize;
        while read < char_len {
            match self.read_byte()? {
                None => {
                    // Truncated sequence — return FFFD; no bytes to push back
                    return Ok(0xFFFD_i32);
                }
                Some(b) => {
                    buf[read] = b;
                    read += 1;
                }
            }
        }

        // Validate the full sequence
        match std::str::from_utf8(&buf[..char_len]) {
            Ok(s) => {
                let c = s.chars().next().unwrap();
                Ok(c as i32)
            }
            Err(e) => {
                // Push back the bytes that are not part of the invalid prefix
                let valid_up_to = e.valid_up_to();
                // error_len() is the length of the invalid sequence (None if truncated)
                let bad_len = e.error_len().unwrap_or(char_len - valid_up_to);
                let skip = valid_up_to + bad_len;
                // Push remaining bytes back
                for &b in buf[skip..char_len].iter().rev() {
                    self.byte_pushback.push_front(b);
                }
                // Return FFFD for the invalid portion
                Ok(0xFFFD_i32)
            }
        }
    }

    /// Reads characters into `buf[offset..offset+length]`, returning number read or 0 at EOF.
    pub fn read_buf(&mut self, buf: &mut [char], offset: usize, length: usize) -> Result<usize, CsvError> {
        if length == 0 {
            return Ok(0);
        }
        let mut count = 0usize;
        let prev_last = self.last_char;
        for i in offset..offset + length {
            // Drain pushback buffer before reading from the underlying stream (mirrors Java's stream read-through)
            let ch = if let Some(pb) = self.pushback.take() { pb } else { self.read_raw()? };
            if ch == END_OF_STREAM {
                if count == 0 {
                    self.last_char = END_OF_STREAM;
                    return Ok(0);
                }
                break;
            }
            // EOL counting
            let prev = if i == offset { prev_last } else { buf[i - 1] as i32 };
            if ch == CR as i32 || (ch == LF as i32 && prev != CR as i32) {
                self.eol_counter += 1;
            }
            buf[i] = char::from_u32(ch as u32).unwrap_or('\u{FFFD}');
            count += 1;
        }
        if count > 0 {
            self.last_char = buf[offset + count - 1] as i32;
        }
        self.position += count as u64;
        Ok(count)
    }

    /// Reads a full line (without the terminator), or `None` at EOF.
    /// Sets lastChar to LF on success, END_OF_STREAM on EOF.
    /// Increments eolCounter.
    /// Honors the 1-char look_ahead pushback before reading the stream.
    pub fn read_line(&mut self) -> Result<Option<String>, CsvError> {
        let mut line = String::new();

        // Consume look_ahead pushback first (mirrors Java BufferedReader.readLine which
        // reads through the same path as read(), honoring any pushed-back char).
        if let Some(pb) = self.pushback.take() {
            if pb == END_OF_STREAM {
                self.last_char = END_OF_STREAM;
                return Ok(None);
            }
            line.reserve(64);
            let c = char::from_u32(pb as u32).unwrap_or('\u{FFFD}');
            // If the pushed-back char is a line terminator, the line is empty
            if pb == LF as i32 {
                self.last_char = LF as i32;
                self.eol_counter += 1;
                return Ok(Some(line));
            }
            if pb == CR as i32 {
                // Peek at next char to consume CRLF
                let next = self.read_raw()?;
                if next != LF as i32 && next != END_OF_STREAM {
                    self.pushback = Some(next);
                }
                self.last_char = LF as i32;
                self.eol_counter += 1;
                return Ok(Some(line));
            }
            line.push(c);
            // Now read the rest of the line via read_raw loop
            loop {
                let ch = self.read_raw()?;
                if ch == END_OF_STREAM {
                    // Line without terminator at EOF
                    self.last_char = LF as i32;
                    self.eol_counter += 1;
                    return Ok(Some(line));
                }
                if ch == LF as i32 {
                    self.last_char = LF as i32;
                    self.eol_counter += 1;
                    return Ok(Some(line));
                }
                if ch == CR as i32 {
                    // Check for CRLF
                    let next = self.read_raw()?;
                    if next != LF as i32 && next != END_OF_STREAM {
                        self.pushback = Some(next);
                    }
                    self.last_char = LF as i32;
                    self.eol_counter += 1;
                    return Ok(Some(line));
                }
                line.push(char::from_u32(ch as u32).unwrap_or('\u{FFFD}'));
            }
        }

        // No pushback — read directly from underlying BufReader via read_line
        // We use the BufReader's read_line for efficiency (it's the hot path for comment lines)
        let n = {
            use std::io::BufRead;
            self.inner.read_line(&mut line).map_err(CsvError::Io)?
        };
        if n == 0 {
            self.last_char = END_OF_STREAM;
            return Ok(None);
        }
        // Strip trailing \r\n / \r / \n
        if line.ends_with('\n') {
            line.pop();
            if line.ends_with('\r') {
                line.pop();
            }
        } else if line.ends_with('\r') {
            line.pop();
        }
        self.last_char = LF as i32;
        self.eol_counter += 1;
        Ok(Some(line))
    }

    /// Peeks at the next character without consuming it.
    /// Does not affect lastChar or line/position counts.
    pub fn look_ahead(&mut self) -> Result<i32, CsvError> {
        if let Some(pb) = self.pushback {
            return Ok(pb);
        }
        let ch = self.read_raw()?;
        self.pushback = Some(ch);
        Ok(ch)
    }

    /// Returns the last character that was read (including END_OF_STREAM / UNDEFINED).
    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number.
    /// Matches Java: at EOL/EOF/UNDEFINED returns eolCounter, else eolCounter+1.
    pub fn current_line_number(&self) -> u64 {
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

    /// Returns the character position (number of chars read so far).
    pub fn get_position(&self) -> u64 {
        self.position
    }

    /// Returns whether the reader is closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Closes the underlying reader.
    pub fn close(&mut self) -> Result<(), CsvError> {
        self.closed = true;
        self.last_char = END_OF_STREAM;
        Ok(())
    }
}

/// Returns the number of bytes for a UTF-8 character based on the first byte.
/// Returns 0 for invalid leading bytes.
fn utf8_char_width(first_byte: u8) -> usize {
    match first_byte {
        0x00..=0x7F => 1,
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => 0, // invalid (includes 0x80-0xBF bare continuations, 0xC0-0xC1 overlong, 0xF5+)
    }
}
