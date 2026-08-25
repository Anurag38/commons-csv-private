use std::collections::VecDeque;
use std::io::{self, BufReader, Read};
use crate::constants::{CR, LF, UNDEFINED};

/// EOF sentinel value (mirrors Java IOUtils.EOF = -1).
pub const EOF: i32 = -1;

/// Computes the UTF-8 byte length of a Unicode code point.
fn utf8_byte_len(cp: u32) -> u64 {
    if cp < 0x80 { 1 }
    else if cp < 0x800 { 2 }
    else if cp < 0x10000 { 3 }
    else { 4 }
}

/// Saved state for mark/reset.
struct MarkState {
    last_char: i32,
    line_number: u64,
    position: u64,
    bytes_read: u64,
    /// Lookahead that was active at mark() time (to be prepended on reset).
    lookahead: Option<i32>,
}

/// Buffered reader with lookahead, line/char/byte counting.
/// Analog of Java's ExtendedBufferedReader.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    /// The last character returned by read() as an i32 code point, EOF=-1, or UNDEFINED=-2.
    last_char: i32,
    /// Count of EOLs seen so far.
    line_number: u64,
    /// Number of characters read.
    position: u64,
    /// Number of bytes read (UTF-8 encoded length).
    bytes_read: u64,
    /// Single-char lookahead from peek().
    lookahead: Option<i32>,
    /// Saved mark state, if any.
    mark_state: Option<MarkState>,
    /// Chars recorded since mark() — replayed on reset().
    mark_recording: Vec<i32>,
    /// Replay buffer (active after reset()).
    replay: VecDeque<i32>,
    /// Whether the reader is closed.
    closed: bool,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Creates a new ExtendedBufferedReader wrapping the given reader.
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: UNDEFINED,
            line_number: 0,
            position: 0,
            bytes_read: 0,
            lookahead: None,
            mark_state: None,
            mark_recording: Vec::new(),
            replay: VecDeque::new(),
            closed: false,
        }
    }

    /// Read one UTF-8 code point from the inner reader.
    /// Returns EOF (-1) at end of stream.
    fn read_char_from_inner(&mut self) -> io::Result<i32> {
        let mut byte = [0u8; 1];
        if self.inner.read(&mut byte)? == 0 {
            return Ok(EOF);
        }
        let b0 = byte[0];
        let cp: u32 = if b0 < 0x80 {
            b0 as u32
        } else if b0 & 0xE0 == 0xC0 {
            let mut rest = [0u8; 1];
            self.inner.read_exact(&mut rest)?;
            ((b0 as u32 & 0x1F) << 6) | (rest[0] as u32 & 0x3F)
        } else if b0 & 0xF0 == 0xE0 {
            let mut rest = [0u8; 2];
            self.inner.read_exact(&mut rest)?;
            ((b0 as u32 & 0x0F) << 12)
                | ((rest[0] as u32 & 0x3F) << 6)
                | (rest[1] as u32 & 0x3F)
        } else {
            let mut rest = [0u8; 3];
            self.inner.read_exact(&mut rest)?;
            ((b0 as u32 & 0x07) << 18)
                | ((rest[0] as u32 & 0x3F) << 12)
                | ((rest[1] as u32 & 0x3F) << 6)
                | (rest[2] as u32 & 0x3F)
        };
        Ok(cp as i32)
    }

    /// Read one raw char from replay buffer or inner, without updating counters or last_char.
    fn read_raw(&mut self) -> io::Result<i32> {
        if let Some(c) = self.replay.pop_front() {
            return Ok(c);
        }
        self.read_char_from_inner()
    }

    /// Update line_number, position, bytes_read for a newly consumed char `current`,
    /// given `prev` as the char that was last_char before this read.
    fn update_counters(&mut self, prev: i32, current: i32) {
        // Line counting (mirrors Java read() logic)
        let cr_val = CR as i32;
        let lf_val = LF as i32;
        if current == cr_val
            || (current == lf_val && prev != cr_val)
        {
            self.line_number += 1;
        }
        // Bytes (UTF-8)
        if current != EOF {
            self.bytes_read += utf8_byte_len(current as u32);
        }
        self.position += 1;
    }

    /// Reads the next character, consuming it. Returns code point or EOF.
    /// Drains lookahead first. Updates last_char / counters. Records if marked.
    pub fn read(&mut self) -> io::Result<i32> {
        let current = if let Some(c) = self.lookahead.take() {
            c
        } else {
            self.read_raw()?
        };
        let prev = self.last_char;
        self.update_counters(prev, current);
        self.last_char = current;
        // Record for mark/reset
        if self.mark_state.is_some() {
            self.mark_recording.push(current);
        }
        Ok(current)
    }

    /// Peeks at the next character without consuming it.
    /// Does NOT update last_char. Stores peeked char in self.lookahead.
    pub fn peek(&mut self) -> io::Result<i32> {
        if let Some(c) = self.lookahead {
            return Ok(c);
        }
        let c = self.read_raw()?;
        self.lookahead = Some(c);
        Ok(c)
    }

    /// Reads a full line, dropping CR/LF/CRLF terminator.
    /// Returns None at EOF.
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let mut buf = String::new();
        loop {
            let current = self.read()?;
            if current == CR as i32 {
                // consume LF if CRLF
                if self.peek()? == LF as i32 {
                    self.read()?;
                }
                break;
            }
            if current == EOF || current == LF as i32 {
                break;
            }
            if let Some(c) = char::from_u32(current as u32) {
                buf.push(c);
            }
        }
        Ok(Some(buf))
    }

    /// Reads up to `len` characters into `buf` starting at `offset`.
    /// Drains lookahead first; then reads remaining via read() to maintain all invariants.
    pub fn read_buf(&mut self, buf: &mut [char], offset: usize, len: usize) -> io::Result<usize> {
        if len == 0 {
            return Ok(0);
        }
        let mut count = 0;
        while count < len {
            let c = self.read()?;
            if c == EOF {
                if count == 0 {
                    return Ok(0);
                }
                break;
            }
            buf[offset + count] = char::from_u32(c as u32).unwrap_or('\0');
            count += 1;
        }
        Ok(count)
    }

    /// Peeks ahead into a char slice for multi-char delimiter matching.
    /// Fills `out` with up to `out.len()` upcoming chars without consuming them.
    /// Returns the number of chars peeked.
    pub fn peek_buf(&mut self, out: &mut [i32]) -> io::Result<usize> {
        // Ensure lookahead is filled (up to out.len() chars) by reading raw chars
        // temporarily into replay, then peeking.
        let n = out.len();
        // Collect chars from lookahead + replay + inner into a temp buffer
        let mut tmp: Vec<i32> = Vec::with_capacity(n);
        if let Some(c) = self.lookahead.take() {
            tmp.push(c);
        }
        // drain existing replay front
        while tmp.len() < n {
            if let Some(c) = self.replay.pop_front() {
                tmp.push(c);
            } else {
                break;
            }
        }
        // read more from inner if needed
        while tmp.len() < n {
            let c = self.read_char_from_inner()?;
            tmp.push(c);
            if c == EOF {
                break;
            }
        }
        // Copy to output
        let count = tmp.len().min(n);
        out[..count].copy_from_slice(&tmp[..count]);
        // Push all back: first char goes into lookahead, rest into replay front
        let mut iter = tmp.into_iter();
        if let Some(first) = iter.next() {
            self.lookahead = Some(first);
        }
        // prepend remaining to replay
        let remaining: Vec<i32> = iter.collect();
        for c in remaining.into_iter().rev() {
            self.replay.push_front(c);
        }
        Ok(count)
    }

    /// Returns the last char returned by read() (code point, EOF, or UNDEFINED).
    pub fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the last char returned by read() (alias for compatibility).
    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number.
    /// If we're mid-line (last_char is not CR/LF/UNDEFINED/EOF), returns line_number + 1.
    pub fn get_line_number(&self) -> u64 {
        let cr_val = CR as i32;
        let lf_val = LF as i32;
        if self.last_char == UNDEFINED || self.last_char == EOF {
            // At start or end of stream: return exact line count
            self.line_number
        } else if self.last_char == cr_val || self.last_char == lf_val {
            // Just finished a line: subtract 1 (return 0-indexed current line)
            self.line_number.saturating_sub(1)
        } else {
            // Mid-line: report current line (1-indexed → use line_number directly)
            self.line_number
        }
    }

    /// Returns the current line number (internal counter, not +1 adjusted).
    pub fn current_line_number(&self) -> u64 {
        self.line_number
    }

    /// Returns the number of characters read so far.
    pub fn get_position(&self) -> u64 {
        self.position
    }

    /// Returns the number of characters read so far (alias).
    pub fn position(&self) -> u64 {
        self.position
    }

    /// Returns the number of bytes read so far.
    pub fn get_bytes_read(&self) -> u64 {
        self.bytes_read
    }

    /// Returns the number of bytes read so far (alias).
    pub fn bytes_read(&self) -> u64 {
        self.bytes_read
    }

    /// Saves the current position so that reset() can restore it.
    pub fn mark(&mut self) {
        self.mark_state = Some(MarkState {
            last_char: self.last_char,
            line_number: self.line_number,
            position: self.position,
            bytes_read: self.bytes_read,
            lookahead: self.lookahead,
        });
        self.mark_recording.clear();
    }

    /// Resets the reader to the last mark() position.
    /// Restores all counters and sets up replay of recorded chars.
    pub fn reset(&mut self) -> io::Result<()> {
        let state = self.mark_state.take().ok_or_else(|| {
            io::Error::new(io::ErrorKind::Other, "No mark set")
        })?;
        self.last_char = state.last_char;
        self.line_number = state.line_number;
        self.position = state.position;
        self.bytes_read = state.bytes_read;

        // Build replay: saved lookahead (if any) + recorded chars
        self.replay.clear();
        if let Some(lc) = state.lookahead {
            self.replay.push_back(lc);
        }
        for &c in &self.mark_recording {
            self.replay.push_back(c);
        }
        self.mark_recording.clear();
        self.lookahead = None;

        // Restore mark_state so subsequent mark/reset still works if mark() is called again
        Ok(())
    }

    /// Returns whether the reader is closed / exhausted.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Closes the reader.
    pub fn close(&mut self) {
        self.last_char = EOF;
        self.closed = true;
    }
}
