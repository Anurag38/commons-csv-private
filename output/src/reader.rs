//! Port of `ExtendedBufferedReader.java` — buffered char reader with
//! lookahead, position tracking, and line-number counting.

use crate::constants::{CR, EOF_SENTINEL, LF, UNDEFINED};
use crate::error::CsvError;
use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read};

/// Sentinel value returned by `read()` / `peek()` at end-of-file.
pub const EOF: i32 = EOF_SENTINEL;

/// Size of the internal decoded-char lookahead buffer.
const CHAR_BUF_SIZE: usize = 4096;

/// A buffered reader that tracks position, line number, and supports
/// single/multi-char lookahead.  Operates on `char` (Unicode scalar) values
/// but counts positions in Java-char (UTF-16 code unit) units to match the
/// reference implementation.
pub struct ExtendedBufferedReader {
    inner: BufReader<Box<dyn Read>>,
    /// Decoded chars ready to serve (filled in bulk from byte buffer).
    char_buf: VecDeque<char>,
    /// Chars that have been peeked but not yet consumed by `read()`.
    peek_buf: VecDeque<char>,
    /// Last char returned by `read()` (not peek).  UNDEFINED at start, EOF at end.
    last_char: i32,
    last_char_mark: i32,
    /// Count of EOL sequences (CR / LF / CRLF) seen so far.
    line_number: u64,
    line_number_mark: u64,
    /// Count of characters read (UTF-16 code units).
    position: u64,
    position_mark: u64,
    // --- mark/reset machinery ---
    /// peek_buf snapshot at last mark().
    mark_saved_peek: Vec<char>,
    /// All chars fetched from source (or peek at mark time) since last mark.
    mark_log: Vec<char>,
    /// Whether we are currently recording reads for mark/reset.
    mark_recording: bool,
    /// Replay buffer populated by reset().
    replay_buf: Vec<char>,
    replay_pos: usize,
}

impl ExtendedBufferedReader {
    /// Create a new reader wrapping any `Read` source.
    pub fn new(reader: impl Read + 'static) -> Self {
        Self {
            inner: BufReader::with_capacity(65536, Box::new(reader)),
            char_buf: VecDeque::with_capacity(CHAR_BUF_SIZE),
            peek_buf: VecDeque::new(),
            last_char: UNDEFINED,
            last_char_mark: UNDEFINED,
            line_number: 0,
            line_number_mark: 0,
            position: 0,
            position_mark: 0,
            mark_saved_peek: Vec::new(),
            mark_log: Vec::new(),
            mark_recording: false,
            replay_buf: Vec::new(),
            replay_pos: 0,
        }
    }

    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------

    /// Fill `char_buf` from the underlying byte source in bulk.
    fn fill_char_buf(&mut self) -> io::Result<()> {
        // Scratch buffer to copy bytes out of BufReader before calling consume.
        let mut tmp = [0u8; 8192];

        while self.char_buf.len() < CHAR_BUF_SIZE {
            // Copy up to tmp.len() bytes out of the BufReader's internal buffer.
            let n = {
                let src = self.inner.fill_buf()?;
                if src.is_empty() {
                    break;
                }
                let n = src.len().min(tmp.len());
                tmp[..n].copy_from_slice(&src[..n]);
                n
            };
            // Decode chars from the copied slice.
            let slice = &tmp[..n];
            let mut i = 0;
            while i < slice.len() && self.char_buf.len() < CHAR_BUF_SIZE {
                let b = slice[i];
                if b < 0x80 {
                    self.char_buf.push_back(b as char);
                    i += 1;
                } else {
                    let w = utf8_char_width(b);
                    if i + w <= slice.len() {
                        match std::str::from_utf8(&slice[i..i + w]) {
                            Ok(s) => {
                                if let Some(c) = s.chars().next() {
                                    self.char_buf.push_back(c);
                                }
                            }
                            Err(_) => self.char_buf.push_back('\u{FFFD}'),
                        }
                        i += w;
                    } else {
                        // Multi-byte char spans buffer boundary — only consume
                        // the bytes up to i; the rest stays in the BufReader.
                        break;
                    }
                }
            }
            self.inner.consume(i);
            if i == 0 {
                // Couldn't make progress (multi-byte char at very start of buf) —
                // fall back to reading single bytes.
                let mut carry: [u8; 4] = [0; 4];
                let w = utf8_char_width(slice[0]);
                for j in 0..w {
                    let mut b = [0u8; 1];
                    if self.inner.read(&mut b)? == 0 { break; }
                    carry[j] = b[0];
                }
                match std::str::from_utf8(&carry[..w]) {
                    Ok(s) => { if let Some(c) = s.chars().next() { self.char_buf.push_back(c); } }
                    Err(_) => self.char_buf.push_back('\u{FFFD}'),
                }
            }
        }
        Ok(())
    }

    /// Get the next raw char from char_buf (filling it if empty),
    /// then from replay buffer.  Returns None at EOF.
    fn next_source_char(&mut self) -> io::Result<Option<char>> {
        // Replay takes priority.
        if self.replay_pos < self.replay_buf.len() {
            let c = self.replay_buf[self.replay_pos];
            self.replay_pos += 1;
            return Ok(Some(c));
        }
        // Serve from char_buf, refilling if necessary.
        if self.char_buf.is_empty() {
            self.fill_char_buf()?;
        }
        Ok(self.char_buf.pop_front())
    }

    // -----------------------------------------------------------------------
    // Public API (mirrors ExtendedBufferedReader.java)
    // -----------------------------------------------------------------------

    /// Read one character.  Returns `EOF` (-1) at end of stream.
    pub fn read(&mut self) -> Result<i32, CsvError> {
        let current: i32;
        if let Some(c) = self.peek_buf.pop_front() {
            if self.mark_recording {
                self.mark_log.push(c);
            }
            current = c as i32;
        } else {
            match self.next_source_char()? {
                None => current = EOF,
                Some(c) => {
                    if self.mark_recording {
                        self.mark_log.push(c);
                    }
                    current = c as i32;
                }
            }
        }
        // Line-number logic (matches Java exactly):
        //   current == CR  → lineNumber++
        //   current == LF && lastChar != CR → lineNumber++
        //   current == EOF && lastChar != CR && lastChar != LF && lastChar != EOF → lineNumber++
        let cr_i = CR as i32;
        let lf_i = LF as i32;
        if current == cr_i
            || (current == lf_i && self.last_char != cr_i)
            || (current == EOF
                && self.last_char != cr_i
                && self.last_char != lf_i
                && self.last_char != EOF)
        {
            self.line_number += 1;
        }
        self.last_char = current;
        self.position += 1;
        Ok(current)
    }

    /// Read up to `buf.len()` characters into `buf`, returning the number read
    /// or `EOF` (-1) at end of stream.  Mirrors `read(char[], int, int)`.
    pub fn read_buf(&mut self, buf: &mut [char]) -> Result<i32, CsvError> {
        let length = buf.len();
        if length == 0 {
            return Ok(0);
        }
        let mut count = 0usize;
        // Drain peek_buf first.
        while count < length {
            match self.peek_buf.pop_front() {
                None => break,
                Some(c) => {
                    if self.mark_recording {
                        self.mark_log.push(c);
                    }
                    buf[count] = c;
                    count += 1;
                }
            }
        }
        // Read from source.
        while count < length {
            match self.next_source_char()? {
                None => break,
                Some(c) => {
                    if self.mark_recording {
                        self.mark_log.push(c);
                    }
                    buf[count] = c;
                    count += 1;
                }
            }
        }
        if count == 0 {
            self.last_char = EOF;
            return Ok(EOF);
        }
        // Update line_number.
        let cr_i = CR as i32;
        for i in 0..count {
            let ch = buf[i];
            if ch == LF {
                let prev = if i > 0 { buf[i - 1] as i32 } else { self.last_char };
                if prev != cr_i {
                    self.line_number += 1;
                }
            } else if ch == CR {
                self.line_number += 1;
            }
        }
        self.last_char = buf[count - 1] as i32;
        self.position += count as u64;
        Ok(count as i32)
    }

    /// Peek at the next character without consuming it. Returns `EOF` at end.
    pub fn peek(&mut self) -> Result<i32, CsvError> {
        if let Some(&c) = self.peek_buf.front() {
            return Ok(c as i32);
        }
        match self.next_source_char()? {
            None => Ok(EOF),
            Some(c) => {
                self.peek_buf.push_back(c);
                Ok(c as i32)
            }
        }
    }

    /// Peek multiple characters into `buf` without consuming them.
    /// Returns the number of chars peeked (may be less at EOF).
    pub fn peek_many(&mut self, buf: &mut [char]) -> Result<usize, CsvError> {
        let n = buf.len();
        while self.peek_buf.len() < n {
            match self.next_source_char()? {
                None => break,
                Some(c) => self.peek_buf.push_back(c),
            }
        }
        let available = self.peek_buf.len().min(n);
        for (i, &c) in self.peek_buf.iter().take(available).enumerate() {
            buf[i] = c;
        }
        Ok(available)
    }

    /// Read a line, dropping the terminating CR/LF/CRLF.
    /// Returns `None` at EOF, otherwise the line contents.
    pub fn read_line(&mut self) -> Result<Option<String>, CsvError> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let mut buffer = String::new();
        loop {
            let current = self.read()?;
            if current == CR as i32 && self.peek()? == LF as i32 {
                self.read()?;
            }
            if current == EOF || current == LF as i32 || current == CR as i32 {
                break;
            }
            buffer.push(char::from_u32(current as u32).unwrap_or('\u{FFFD}'));
        }
        Ok(Some(buffer))
    }

    /// Mark the current position.
    pub fn mark(&mut self, _read_ahead_limit: usize) {
        self.line_number_mark = self.line_number;
        self.last_char_mark = self.last_char;
        self.position_mark = self.position;
        // Save current peek_buf (chars buffered but not yet read).
        self.mark_saved_peek = self.peek_buf.iter().copied().collect();
        self.mark_log.clear();
        self.mark_recording = true;
        // Also clear any leftover replay (a reset followed by another mark).
        self.replay_buf.clear();
        self.replay_pos = 0;
    }

    /// Reset to the last mark.
    pub fn reset(&mut self) {
        self.line_number = self.line_number_mark;
        self.last_char = self.last_char_mark;
        self.position = self.position_mark;
        // Replay = saved peek at mark time + chars read from source since mark.
        self.replay_buf = self.mark_saved_peek.clone();
        self.replay_buf.extend_from_slice(&self.mark_log);
        self.replay_pos = 0;
        self.peek_buf.clear();
        self.mark_recording = false;
        self.mark_log.clear();
    }

    /// Return the last character read (not peeked).
    pub fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Return the current line number.
    /// Java semantics: if lastChar is CR/LF/UNDEFINED/EOF return counter directly;
    /// otherwise add 1 (we are mid-line).
    pub fn get_line_number(&self) -> u64 {
        let cr_i = CR as i32;
        let lf_i = LF as i32;
        if self.last_char == cr_i
            || self.last_char == lf_i
            || self.last_char == UNDEFINED
            || self.last_char == EOF
        {
            self.line_number
        } else {
            self.line_number + 1
        }
    }

    /// Return the number of characters consumed so far.
    pub fn get_position(&self) -> u64 {
        self.position
    }

    /// Return bytes read (stub — byte tracking is out of scope; returns position).
    pub fn get_bytes_read(&self) -> u64 {
        self.position
    }

    /// Close the reader (sets last_char to EOF).
    pub fn close(&mut self) {
        self.last_char = EOF;
    }
}

// ---------------------------------------------------------------------------
// UTF-8 width helper
// ---------------------------------------------------------------------------

#[inline]
fn utf8_char_width(b: u8) -> usize {
    if b < 0x80 { 1 }
    else if b < 0xE0 { 2 }
    else if b < 0xF0 { 3 }
    else { 4 }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn make(s: &str) -> ExtendedBufferedReader {
        ExtendedBufferedReader::new(std::io::Cursor::new(s.to_string().into_bytes()))
    }

    #[test]
    fn test_read_basic() {
        let mut r = make("ab");
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), EOF);
    }

    #[test]
    fn test_peek_does_not_consume() {
        let mut r = make("ab");
        assert_eq!(r.peek().unwrap(), 'a' as i32);
        assert_eq!(r.peek().unwrap(), 'a' as i32);
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.read().unwrap(), 'b' as i32);
    }

    #[test]
    fn test_peek_many() {
        let mut r = make("abcd");
        let mut buf = ['\0'; 3];
        assert_eq!(r.peek_many(&mut buf).unwrap(), 3);
        assert_eq!(buf, ['a', 'b', 'c']);
        // peek doesn't advance position
        assert_eq!(r.get_position(), 0);
        assert_eq!(r.read().unwrap(), 'a' as i32);
    }

    #[test]
    fn test_position() {
        let mut r = make("hello");
        for _ in 0..5 { r.read().unwrap(); }
        assert_eq!(r.get_position(), 5);
    }

    #[test]
    fn test_last_char_undefined_at_start() {
        let r = make("x");
        assert_eq!(r.get_last_char(), UNDEFINED);
    }

    #[test]
    fn test_last_char_eof() {
        let mut r = make("");
        r.read().unwrap();
        assert_eq!(r.get_last_char(), EOF);
    }

    #[test]
    fn test_line_number_initial() {
        // Before any read: lastChar=UNDEFINED → return lineNumber=0
        let r = make("a\nb");
        assert_eq!(r.get_line_number(), 0);
    }

    #[test]
    fn test_line_number_lf() {
        let mut r = make("a\nb\n");
        r.read().unwrap(); // 'a': lastChar='a', lineNumber=0 → get=1
        assert_eq!(r.get_line_number(), 1);
        r.read().unwrap(); // '\n': lineNumber=1, lastChar=LF → get=1
        assert_eq!(r.get_line_number(), 1);
        r.read().unwrap(); // 'b': lastChar='b', lineNumber=1 → get=2
        assert_eq!(r.get_line_number(), 2);
        r.read().unwrap(); // '\n': lineNumber=2, lastChar=LF → get=2
        assert_eq!(r.get_line_number(), 2);
        // EOF: lastChar=LF so no increment; then lastChar=EOF
        r.read().unwrap();
        assert_eq!(r.get_line_number(), 2);
    }

    #[test]
    fn test_line_number_cr() {
        let mut r = make("a\rb");
        r.read().unwrap(); // 'a': lastChar='a', lineNumber=0 → get=1
        assert_eq!(r.get_line_number(), 1);
        r.read().unwrap(); // CR: lineNumber=1, lastChar=CR → get=1
        assert_eq!(r.get_line_number(), 1);
        r.read().unwrap(); // 'b': lastChar='b', lineNumber=1 → get=2
        assert_eq!(r.get_line_number(), 2);
    }

    #[test]
    fn test_line_number_crlf() {
        let mut r = make("a\r\nb");
        r.read().unwrap(); // 'a': lastChar='a', lineNumber=0 → get=1
        assert_eq!(r.get_line_number(), 1);
        r.read().unwrap(); // CR: lineNumber=1, lastChar=CR → get=1
        assert_eq!(r.get_line_number(), 1);
        r.read().unwrap(); // LF, lastChar==CR → no increment; lastChar=LF → get=1
        assert_eq!(r.get_line_number(), 1);
        r.read().unwrap(); // 'b': lastChar='b', lineNumber=1 → get=2
        assert_eq!(r.get_line_number(), 2);
    }

    #[test]
    fn test_line_number_no_trailing_newline() {
        let mut r = make("abc");
        r.read().unwrap(); r.read().unwrap(); r.read().unwrap();
        // lastChar='c', lineNumber=0 → get=1
        assert_eq!(r.get_line_number(), 1);
        // EOF: lastChar='c' (not CR/LF/EOF) → lineNumber++ → lineNumber=1
        r.read().unwrap();
        // lastChar=EOF → return lineNumber=1
        assert_eq!(r.get_line_number(), 1);
    }

    #[test]
    fn test_read_line_lf() {
        let mut r = make("hello\nworld");
        assert_eq!(r.read_line().unwrap(), Some("hello".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("world".to_string()));
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn test_read_line_cr() {
        let mut r = make("hello\rworld");
        assert_eq!(r.read_line().unwrap(), Some("hello".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("world".to_string()));
    }

    #[test]
    fn test_read_line_crlf() {
        let mut r = make("hello\r\nworld");
        assert_eq!(r.read_line().unwrap(), Some("hello".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("world".to_string()));
    }

    #[test]
    fn test_read_line_empty_at_eof() {
        let mut r = make("");
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn test_read_line_increments_line_number() {
        let mut r = make("a\nb\nc");
        r.read_line().unwrap(); // reads "a\n"
        assert_eq!(r.get_line_number(), 1);
        r.read_line().unwrap(); // reads "b\n"
        assert_eq!(r.get_line_number(), 2);
    }

    #[test]
    fn test_mark_reset() {
        let mut r = make("abcd");
        r.read().unwrap(); // 'a'
        r.mark(100);
        r.read().unwrap(); // 'b'
        r.read().unwrap(); // 'c'
        r.reset();
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), 'c' as i32);
        assert_eq!(r.read().unwrap(), 'd' as i32);
    }

    #[test]
    fn test_mark_reset_position() {
        let mut r = make("abcd");
        r.read().unwrap(); // 'a', position=1
        assert_eq!(r.get_position(), 1);
        r.mark(100);
        r.read().unwrap(); r.read().unwrap(); // position=3
        assert_eq!(r.get_position(), 3);
        r.reset();
        assert_eq!(r.get_position(), 1);
        assert_eq!(r.read().unwrap(), 'b' as i32);
    }

    #[test]
    fn test_mark_reset_with_peek() {
        let mut r = make("abcd");
        r.mark(10);
        assert_eq!(r.peek().unwrap(), 'a' as i32); // peeked but not read
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // 'b'
        r.reset();
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), 'c' as i32);
    }

    #[test]
    fn test_read_buf() {
        let mut r = make("hello");
        let mut buf = ['\0'; 3];
        assert_eq!(r.read_buf(&mut buf).unwrap(), 3);
        assert_eq!(&buf, &['h', 'e', 'l']);
        assert_eq!(r.read_buf(&mut buf).unwrap(), 2);
        assert_eq!(&buf[..2], &['l', 'o']);
    }

    #[test]
    fn test_read_buf_eof() {
        let mut r = make("");
        let mut buf = ['\0'; 3];
        assert_eq!(r.read_buf(&mut buf).unwrap(), EOF);
    }

    #[test]
    fn test_multibyte_unicode() {
        // 'é' is U+00E9, 2 bytes UTF-8, 1 UTF-16 unit
        let mut r = make("é");
        assert_eq!(r.read().unwrap(), 'é' as i32);
        assert_eq!(r.get_position(), 1);
    }

    #[test]
    fn test_close_sets_last_char_eof() {
        let mut r = make("abc");
        r.close();
        assert_eq!(r.get_last_char(), EOF);
    }

    #[test]
    fn test_multiple_crlf_line_count() {
        let mut r = make("a\r\nb\r\nc");
        // consume everything
        while r.read().unwrap() != EOF {}
        // 2 CRLF sequences → lineNumber=2; lastChar=EOF, no trailing newline → +1 = 3
        // But lastChar=EOF → get_line_number() = lineNumber
        assert_eq!(r.get_line_number(), 3);
    }
}
