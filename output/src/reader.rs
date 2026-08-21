use std::io::{self, BufRead, BufReader, Read};
use crate::constants::{self, CR, LF};

/// EOF sentinel value (mirrors Java's IOUtils.EOF = -1).
pub const EOF: i32 = -1;

/// A buffered reader that tracks line numbers, character position, and supports
/// single-character lookahead.  Ported from ExtendedBufferedReader.java.
///
/// ## Byte tracking
/// `get_bytes_read()` always returns 0.  CharsetEncoder-based byte tracking is
/// out of scope for this port (CSV control characters are ASCII; the caller that
/// needs byte offsets should wrap the underlying `Read` in a counting adapter).
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    /// The last character returned by `read()` (not `peek()`).
    /// Initialised to `UNDEFINED` (-2); set to `EOF` (-1) when `close()` is called.
    last_char: i32,
    last_char_mark: i32,
    /// Number of end-of-line sequences seen so far (0-based).
    line_number: i64,
    line_number_mark: i64,
    /// Number of characters consumed so far.
    position: i64,
    position_mark: i64,
    /// Whether the stream has been closed.
    closed: bool,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Creates a new reader wrapping `reader`.
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: constants::UNDEFINED,
            last_char_mark: constants::UNDEFINED,
            line_number: 0,
            line_number_mark: 0,
            position: 0,
            position_mark: 0,
            closed: false,
        }
    }

    // ------------------------------------------------------------------
    // Accessors
    // ------------------------------------------------------------------

    /// Returns the last character that was read (`UNDEFINED` before any read,
    /// `EOF` after close or end-of-stream).
    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number, adjusted for mid-line position.
    ///
    /// Mirrors `getLineNumber()`: when `last_char` is CR, LF, UNDEFINED, or EOF
    /// the stored counter is already accurate; otherwise we add 1 because the
    /// counter is incremented only when the EOL character is consumed.
    pub fn get_line_number(&self) -> i64 {
        if self.last_char == CR as i32
            || self.last_char == LF as i32
            || self.last_char == constants::UNDEFINED
            || self.last_char == EOF
        {
            self.line_number
        } else {
            self.line_number + 1
        }
    }

    /// Alias for `get_position()` — used by the Lexer.
    pub fn position(&self) -> i64 {
        self.get_position()
    }

    /// Alias for `get_line_number()` — used by the Lexer.
    pub fn current_line_number(&self) -> i64 {
        self.get_line_number()
    }

    /// Returns the current character position (number of characters consumed).
    pub fn get_position(&self) -> i64 {
        self.position
    }

    /// Returns 0.  Byte tracking via CharsetEncoder is out of scope; callers
    /// that need byte offsets should wrap the underlying source independently.
    pub fn get_bytes_read(&self) -> i64 {
        0
    }

    // ------------------------------------------------------------------
    // Core read / peek
    // ------------------------------------------------------------------

    /// Reads and consumes the next character, returning it as `i32`.
    /// Returns `EOF` (-1) at end-of-stream.
    ///
    /// Line-number tracking rules (mirrors Java):
    /// * CR always increments.
    /// * LF increments only when the previous char was not CR (avoids double-count for CRLF).
    /// * EOF increments when the previous char was not CR, LF, or EOF (counts a final
    ///   unterminated line).
    pub fn read(&mut self) -> io::Result<i32> {
        let current = self.read_raw_char()?;
        if current == CR as i32
            || (current == LF as i32 && self.last_char != CR as i32)
            || (current == EOF && self.last_char != CR as i32
                && self.last_char != LF as i32
                && self.last_char != EOF)
        {
            self.line_number += 1;
        }
        self.last_char = current;
        self.position += 1;
        Ok(self.last_char)
    }

    /// Reads `len` characters into `buf[offset..]` without updating `last_char`
    /// or `line_number` via single-char bookkeeping.  Instead the full slice is
    /// scanned for EOL sequences after the read — matching the Java
    /// `read(char[], int, int)` override.
    ///
    /// Returns the number of characters read, or -1 at EOF.
    ///
    /// ### Note on EOF handling
    /// When `len == EOF` (-1) is returned by the underlying reader, `position`
    /// is **not** decremented.  Java's unconditional `position += len` would
    /// subtract 1 at EOF, which is a latent bug in the reference we deliberately
    /// avoid here.
    pub fn read_buf(&mut self, buf: &mut [char], offset: usize, length: usize) -> io::Result<i32> {
        if length == 0 {
            return Ok(0);
        }
        // Read `length` bytes from the inner reader into a temporary byte buf,
        // then convert to chars (ASCII / UTF-8 scalar).
        let mut byte_buf = vec![0u8; length];
        let n = self.inner.read(&mut byte_buf)?;
        if n == 0 {
            // EOF
            self.last_char = EOF;
            return Ok(EOF);
        }
        // Decode as UTF-8 chars.
        let s = String::from_utf8_lossy(&byte_buf[..n]);
        let chars: Vec<char> = s.chars().collect();
        let read_len = chars.len();
        for (i, &ch) in chars.iter().enumerate() {
            buf[offset + i] = ch;
        }

        // Update line_number by scanning the consumed slice.
        for i in 0..read_len {
            let ch = buf[offset + i];
            if ch == LF {
                let prev = if i > 0 { buf[offset + i - 1] as i32 } else { self.last_char };
                if prev != CR as i32 {
                    self.line_number += 1;
                }
            } else if ch == CR {
                self.line_number += 1;
            }
        }
        self.last_char = buf[offset + read_len - 1] as i32;
        // Update position by the number of chars decoded. Java also does
        // `position += len` unconditionally in the bulk-read path; we only skip
        // this on the EOF early-return above (avoiding the position-- latent bug
        // that Java's `position += -1` would introduce).
        self.position += read_len as i64;
        Ok(read_len as i32)
    }

    /// Returns the next character without consuming it, or `EOF` at end-of-stream.
    /// Does **not** update `last_char`, `line_number`, or `position`.
    pub fn peek(&mut self) -> io::Result<i32> {
        let buf = self.inner.fill_buf()?;
        if buf.is_empty() {
            return Ok(EOF);
        }
        // Decode first UTF-8 scalar from the buffer.
        // CSV control characters are ASCII so the common path is a single byte.
        let ch = decode_first_char(buf);
        Ok(ch as i32)
    }

    /// Returns up to `n` lookahead characters without consuming them.
    /// Fewer than `n` characters are returned when the buffer holds less or EOF
    /// is reached.  Does **not** update any counters.
    ///
    /// The lookahead slice is decoded in one pass via `str::from_utf8` where
    /// possible, falling back to lossy conversion.
    pub fn peek_n(&mut self, n: usize) -> io::Result<Vec<char>> {
        let buf = self.inner.fill_buf()?;
        if buf.is_empty() {
            return Ok(Vec::new());
        }
        let slice = if buf.len() >= n { &buf[..n] } else { buf };
        // One-pass UTF-8 decode of the lookahead slice.
        let chars: Vec<char> = if let Ok(s) = std::str::from_utf8(slice) {
            s.chars().take(n).collect()
        } else {
            String::from_utf8_lossy(slice).chars().take(n).collect()
        };
        Ok(chars)
    }

    // ------------------------------------------------------------------
    // readLine (for comment handling)
    // ------------------------------------------------------------------

    /// Reads the next line, stripping CR / LF / CRLF terminators.
    /// Returns `None` at EOF.
    ///
    /// Sets `last_char` to the last EOL character consumed, or to `EOF` when
    /// the line was terminated by end-of-stream without a newline sequence.
    ///
    /// This method should only be called when processing a comment line;
    /// otherwise information about delimiter positions may be lost.
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let mut buf = String::with_capacity(64);
        loop {
            let current = self.read()?;
            if current == CR as i32 {
                let next = self.peek()?;
                if next == LF as i32 {
                    self.read()?;
                }
            }
            if current == EOF || current == LF as i32 || current == CR as i32 {
                break;
            }
            buf.push(char::from_u32(current as u32).unwrap_or('\u{FFFD}'));
        }
        Ok(Some(buf))
    }

    // ------------------------------------------------------------------
    // Mark / Reset
    // ------------------------------------------------------------------

    /// Checkpoints the line-number, position, and `last_char` counters.
    ///
    /// **Limitation**: only counters are checkpointed.  The underlying
    /// `BufReader`'s byte-stream position cannot be rewound via Rust's
    /// `BufRead` API without additional bookkeeping; callers that need true
    /// stream-rewind should wrap the source in a `std::io::Cursor` or similar.
    pub fn mark(&mut self) {
        self.line_number_mark = self.line_number;
        self.last_char_mark = self.last_char;
        self.position_mark = self.position;
    }

    /// Restores the counters saved by the last `mark()` call.
    ///
    /// See the limitation note on `mark()`.
    pub fn reset(&mut self) {
        self.line_number = self.line_number_mark;
        self.last_char = self.last_char_mark;
        self.position = self.position_mark;
    }

    // ------------------------------------------------------------------
    // Close
    // ------------------------------------------------------------------

    /// Closes the stream.  Sets `last_char` to `EOF` before releasing resources.
    pub fn close(&mut self) {
        self.last_char = EOF;
        self.closed = true;
    }

    /// Returns `true` if the next character would be `EOF`.
    pub fn is_eof(&mut self) -> io::Result<bool> {
        Ok(self.peek()? == EOF)
    }

    // ------------------------------------------------------------------
    // Private helpers
    // ------------------------------------------------------------------

    /// Reads a single raw character from the inner reader.
    /// Returns `EOF` at end-of-stream.
    fn read_raw_char(&mut self) -> io::Result<i32> {
        let buf = self.inner.fill_buf()?;
        if buf.is_empty() {
            return Ok(EOF);
        }
        let ch = decode_first_char(buf);
        let byte_len = ch.len_utf8();
        self.inner.consume(byte_len);
        Ok(ch as i32)
    }
}

/// Decodes the first UTF-8 scalar from `buf`.  Assumes `buf` is non-empty.
/// Falls back to the replacement character on invalid sequences.
fn decode_first_char(buf: &[u8]) -> char {
    // Fast path: ASCII
    if buf[0] < 0x80 {
        return buf[0] as char;
    }
    // Multi-byte: try to parse a valid UTF-8 scalar.
    let width = utf8_char_width(buf[0]);
    if width <= buf.len() {
        if let Ok(s) = std::str::from_utf8(&buf[..width]) {
            if let Some(ch) = s.chars().next() {
                return ch;
            }
        }
    }
    '\u{FFFD}'
}

/// Returns the expected byte-width of a UTF-8 sequence given its leading byte.
fn utf8_char_width(b: u8) -> usize {
    match b {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 1, // continuation byte or invalid — treat as single
    }
}

impl<R: Read> Drop for ExtendedBufferedReader<R> {
    fn drop(&mut self) {
        self.close();
    }
}

// ==========================================================================
// Unit tests
// ==========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn make_reader(s: &str) -> ExtendedBufferedReader<std::io::Cursor<Vec<u8>>> {
        ExtendedBufferedReader::new(std::io::Cursor::new(s.as_bytes().to_vec()))
    }

    // --- initial state ---

    #[test]
    fn test_initial_last_char() {
        let r = make_reader("a");
        assert_eq!(r.last_char(), constants::UNDEFINED);
    }

    #[test]
    fn test_initial_line_number() {
        let r = make_reader("a");
        // last_char == UNDEFINED → counter branch (no +1): line_number starts at 0
        assert_eq!(r.get_line_number(), 0);
    }

    #[test]
    fn test_initial_position() {
        let r = make_reader("a");
        assert_eq!(r.get_position(), 0);
    }

    // --- read() basic ---

    #[test]
    fn test_read_single_char() {
        let mut r = make_reader("a");
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.last_char(), 'a' as i32);
        assert_eq!(r.get_position(), 1);
    }

    #[test]
    fn test_read_eof() {
        let mut r = make_reader("");
        assert_eq!(r.read().unwrap(), EOF);
        assert_eq!(r.last_char(), EOF);
    }

    #[test]
    fn test_read_eof_increments_line_when_not_preceded_by_newline() {
        let mut r = make_reader("a");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // EOF
        assert_eq!(r.line_number, 1); // EOF after non-newline increments
    }

    // --- line number tracking ---

    #[test]
    fn test_cr_increments_line() {
        let mut r = make_reader("\r");
        r.read().unwrap();
        assert_eq!(r.line_number, 1);
    }

    #[test]
    fn test_lf_increments_line() {
        let mut r = make_reader("\n");
        r.read().unwrap();
        assert_eq!(r.line_number, 1);
    }

    #[test]
    fn test_crlf_increments_once() {
        let mut r = make_reader("\r\n");
        r.read().unwrap(); // CR -> line_number=1
        r.read().unwrap(); // LF after CR -> no increment
        assert_eq!(r.line_number, 1);
    }

    #[test]
    fn test_two_lf_increments_twice() {
        let mut r = make_reader("\n\n");
        r.read().unwrap();
        r.read().unwrap();
        assert_eq!(r.line_number, 2);
    }

    #[test]
    fn test_get_line_number_mid_line() {
        let mut r = make_reader("ab\n");
        r.read().unwrap(); // 'a'
        assert_eq!(r.get_line_number(), 1); // mid-line → +1
        r.read().unwrap(); // 'b'
        assert_eq!(r.get_line_number(), 1);
        r.read().unwrap(); // '\n'
        assert_eq!(r.get_line_number(), 1); // at EOL → exact
    }

    #[test]
    fn test_get_line_number_undefined_state() {
        let r = make_reader("a");
        // lastChar == UNDEFINED → "exact" branch → return lineNumber (0)
        assert_eq!(r.get_line_number(), 0);
    }

    // --- peek() ---

    #[test]
    fn test_peek_does_not_consume() {
        let mut r = make_reader("ab");
        assert_eq!(r.peek().unwrap(), 'a' as i32);
        assert_eq!(r.peek().unwrap(), 'a' as i32);
        assert_eq!(r.last_char(), constants::UNDEFINED); // not consumed
        assert_eq!(r.get_position(), 0);
    }

    #[test]
    fn test_peek_then_read() {
        let mut r = make_reader("ab");
        assert_eq!(r.peek().unwrap(), 'a' as i32);
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.peek().unwrap(), 'b' as i32);
    }

    #[test]
    fn test_peek_eof() {
        let mut r = make_reader("");
        assert_eq!(r.peek().unwrap(), EOF);
    }

    // --- read_line() ---

    #[test]
    fn test_read_line_lf() {
        let mut r = make_reader("hello\nworld");
        assert_eq!(r.read_line().unwrap(), Some("hello".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("world".to_string()));
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn test_read_line_cr() {
        let mut r = make_reader("hello\rworld");
        assert_eq!(r.read_line().unwrap(), Some("hello".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("world".to_string()));
    }

    #[test]
    fn test_read_line_crlf() {
        let mut r = make_reader("hello\r\nworld");
        assert_eq!(r.read_line().unwrap(), Some("hello".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("world".to_string()));
    }

    #[test]
    fn test_read_line_empty_line() {
        let mut r = make_reader("\n\n");
        assert_eq!(r.read_line().unwrap(), Some("".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("".to_string()));
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn test_read_line_eof() {
        let mut r = make_reader("");
        assert_eq!(r.read_line().unwrap(), None);
    }

    // --- mark / reset ---

    #[test]
    fn test_mark_reset_counters() {
        let mut r = make_reader("ab\ncd");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // 'b'
        r.read().unwrap(); // '\n'
        r.mark();
        let ln = r.line_number;
        let pos = r.get_position();
        let lc = r.last_char();
        r.read().unwrap(); // 'c'
        r.reset();
        assert_eq!(r.line_number, ln);
        assert_eq!(r.get_position(), pos);
        assert_eq!(r.last_char(), lc);
    }

    // --- close ---

    #[test]
    fn test_close_sets_last_char_eof() {
        let mut r = make_reader("abc");
        r.close();
        assert_eq!(r.last_char(), EOF);
    }

    // --- is_eof ---

    #[test]
    fn test_is_eof() {
        let mut r = make_reader("");
        assert!(r.is_eof().unwrap());
    }

    #[test]
    fn test_is_not_eof() {
        let mut r = make_reader("a");
        assert!(!r.is_eof().unwrap());
    }

    // --- get_bytes_read ---

    #[test]
    fn test_get_bytes_read_always_zero() {
        let mut r = make_reader("hello");
        r.read().unwrap();
        r.read().unwrap();
        assert_eq!(r.get_bytes_read(), 0);
    }

    // --- peek_n ---

    #[test]
    fn test_peek_n() {
        let mut r = make_reader("abcde");
        let chars = r.peek_n(3).unwrap();
        assert_eq!(chars, vec!['a', 'b', 'c']);
        // not consumed
        assert_eq!(r.get_position(), 0);
    }
}
