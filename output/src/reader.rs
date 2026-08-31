use std::collections::VecDeque;
use std::io::{self, BufReader, Read};
use crate::constants::{CR, LF, UNDEFINED};

const EOF: i32 = -1;

/// Extended buffered reader providing char lookahead, line/char/byte counting.
/// Operates over bytes (ISO-8859-1: each byte is one code unit = one char).
pub struct ExtendedBufferedReader {
    inner: BufReader<Box<dyn Read>>,
    last_char: i32,
    line_number: u64,
    position: u64,
    bytes_read: u64,
    /// Lookahead buffer for peek / peek_n (non-consuming).
    peek_buf: VecDeque<i32>,
}

impl ExtendedBufferedReader {
    pub fn new(reader: Box<dyn Read>) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: UNDEFINED,
            line_number: 0,
            position: 0,
            bytes_read: 0,
            peek_buf: VecDeque::new(),
        }
    }

    /// Read one raw byte from inner without updating state.
    fn read_raw(&mut self) -> io::Result<i32> {
        let mut buf = [0u8; 1];
        match self.inner.read(&mut buf) {
            Ok(0) => Ok(EOF),
            Ok(_) => Ok(buf[0] as i32),
            Err(e) => Err(e),
        }
    }

    /// Ensure at least `n` chars are in peek_buf.
    fn fill_peek(&mut self, n: usize) -> io::Result<()> {
        while self.peek_buf.len() < n {
            let ch = self.read_raw()?;
            self.peek_buf.push_back(ch);
            if ch == EOF {
                break;
            }
        }
        Ok(())
    }

    /// Update state variables after consuming `current`.
    fn update_state(&mut self, prev_last: i32, current: i32) {
        if current == CR as i32
            || (current == LF as i32 && prev_last != CR as i32)
            || (current == EOF
                && prev_last != CR as i32
                && prev_last != LF as i32
                && prev_last != EOF)
        {
            self.line_number += 1;
        }
        if current != EOF {
            self.bytes_read += 1;
        }
        self.position += 1;
        self.last_char = current;
    }

    /// Read the next code unit (byte as i32), or -1 for EOF.
    pub fn read(&mut self) -> io::Result<i32> {
        let current = if let Some(ch) = self.peek_buf.pop_front() {
            ch
        } else {
            self.read_raw()?
        };
        let prev = self.last_char;
        self.update_state(prev, current);
        Ok(current)
    }

    /// Peek at the next code unit without consuming it.
    pub fn peek(&mut self) -> io::Result<i32> {
        self.fill_peek(1)?;
        Ok(self.peek_buf.front().copied().unwrap_or(EOF))
    }

    /// Peek at the next `buf.len()` chars. Fills buf; does NOT consume.
    pub fn peek_n(&mut self, buf: &mut Vec<i32>) -> io::Result<()> {
        let n = buf.len();
        self.fill_peek(n)?;
        for (i, slot) in buf.iter_mut().enumerate() {
            *slot = self.peek_buf.get(i).copied().unwrap_or(EOF);
        }
        Ok(())
    }

    /// Consume exactly `buf.len()` chars.
    /// Returns EOF (-1) if nothing was consumed, otherwise count consumed.
    pub fn read_n(&mut self, buf: &mut Vec<i32>) -> io::Result<i32> {
        let mut count = 0i32;
        for slot in buf.iter_mut() {
            let ch = self.read()?;
            *slot = ch;
            if ch == EOF {
                break;
            }
            count += 1;
        }
        if count == 0 { Ok(EOF) } else { Ok(count) }
    }

    /// Read a line (consumes through the line terminator, returns content without it).
    /// Returns None if at EOF before reading anything.
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let mut buf = String::with_capacity(128);
        loop {
            let current = self.read()?;
            if current == CR as i32 {
                if self.peek()? == LF as i32 {
                    self.read()?;
                }
                break;
            }
            if current == EOF || current == LF as i32 {
                break;
            }
            buf.push(current as u8 as char);
        }
        Ok(Some(buf))
    }

    /// Bulk-scan and consume a run of ordinary ASCII bytes (bytes 0–127 that are NOT
    /// marked in `significant`). Appends the bytes to `out` as UTF-8 chars and
    /// updates bytes_read / position / last_char. Does NOT update `line_number` —
    /// callers must mark CR (0x0D) and LF (0x0A) as significant to guarantee that
    /// no line terminators appear in the run.
    ///
    /// Returns 0 if the next byte is significant, non-ASCII (≥128), or peek_buf is
    /// non-empty (let the per-char path drain buffered lookahead first).
    pub fn bulk_read_ordinary_ascii(&mut self, significant: &[bool; 256], out: &mut String) -> io::Result<usize> {
        use std::io::BufRead;
        // If we have buffered peek bytes, let the per-char path drain them first.
        if !self.peek_buf.is_empty() {
            return Ok(0);
        }
        // Use a block to limit the fill_buf borrow so we can call consume() after.
        let (n, last_byte) = {
            let buf = self.inner.fill_buf()?;
            if buf.is_empty() {
                return Ok(0);
            }
            // Find the length of the contiguous run of non-significant ASCII bytes.
            let n = buf.iter().position(|&b| b >= 128 || significant[b as usize]).unwrap_or(buf.len());
            if n == 0 {
                return Ok(0);
            }
            let last_byte = buf[n - 1];
            // All bytes < 128 are valid single-byte UTF-8.
            out.push_str(std::str::from_utf8(&buf[..n]).expect("all bytes < 128 are valid UTF-8"));
            (n, last_byte)
        }; // buf borrow released here
        self.inner.consume(n);
        // CR and LF are marked significant, so none of these bytes alter line_number.
        self.bytes_read += n as u64;
        self.position += n as u64;
        self.last_char = last_byte as i32;
        Ok(n)
    }

    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number with the Java +1 mid-line correction.
    pub fn line_number(&self) -> u64 {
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

    pub fn position(&self) -> u64 {
        self.position
    }

    pub fn bytes_read(&self) -> u64 {
        self.bytes_read
    }

    /// Returns true if last_char is at start of line (UNDEFINED, CR, LF).
    pub fn is_start_of_line(&self) -> bool {
        self.last_char == UNDEFINED
            || self.last_char == LF as i32
            || self.last_char == CR as i32
    }
}
