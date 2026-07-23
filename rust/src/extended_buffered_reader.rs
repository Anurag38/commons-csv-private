use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};

use crate::constants::{CR, LF, UNDEFINED};
use crate::CsvError;

/// EOF sentinel, mirrors Java's IOUtils.EOF = -1.
pub(crate) const EOF: i32 = -1;

/// A special buffered reader supporting look-ahead, line tracking, position tracking,
/// and optional byte-count tracking.
///
/// Mirrors `ExtendedBufferedReader` from Apache Commons CSV.
///
/// - `get_last_char()` returns the last character read (as `i32`), or `UNDEFINED` before
///   any read, or `EOF` after the stream ends.
/// - `get_line_number()` returns the count of complete line-endings seen (CR, LF, CRLF).
/// - `get_position()` returns the count of characters read so far.
/// - `peek()` returns the next character without consuming it.
/// - `peek_buf(buf)` fills a `&mut [char]` with the next N characters without consuming.
/// - `read_line()` reads a line, stripping the line terminator(s).
/// - `mark()` / `reset()` save and restore reader state (position + internal buffer).
pub(crate) struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,

    /// Decoded characters that have been peeked or buffered but not yet consumed.
    lookahead: VecDeque<char>,

    /// The last character returned by `read()` (not `peek()`).
    last_char: i32,

    /// Number of line endings (CR, LF, or CRLF pair) seen so far.
    line_number: u64,

    /// Number of characters consumed so far.
    position: u64,

    /// Number of bytes read so far (UTF-8 byte count, only when tracking is enabled).
    bytes_read: u64,

    /// Whether to track bytes.
    track_bytes: bool,

    // Mark state — saved snapshots for reset().
    mark_last_char: i32,
    mark_line_number: u64,
    mark_position: u64,
    mark_bytes_read: u64,
    /// Saved lookahead buffer at mark time, plus any characters consumed after the mark.
    mark_lookahead: Option<VecDeque<char>>,
    /// Characters consumed since mark() was called (prepended to lookahead on reset()).
    since_mark: Vec<char>,
    /// Whether we are currently in a mark-tracking state.
    marked: bool,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Constructs a new instance wrapping `reader` without byte tracking.
    pub(crate) fn new(reader: R) -> Self {
        Self::with_byte_tracking(reader, false)
    }

    /// Constructs a new instance with optional byte tracking.
    pub(crate) fn with_byte_tracking(reader: R, track_bytes: bool) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            lookahead: VecDeque::new(),
            last_char: UNDEFINED,
            line_number: 0,
            position: 0,
            bytes_read: 0,
            track_bytes,
            mark_last_char: UNDEFINED,
            mark_line_number: 0,
            mark_position: 0,
            mark_bytes_read: 0,
            mark_lookahead: None,
            since_mark: Vec::new(),
            marked: false,
        }
    }

    /// Returns the last character returned by `read()` (not `peek()`).
    ///
    /// Returns `UNDEFINED` if nothing has been read yet, or `EOF` at end-of-stream.
    pub(crate) fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number.
    ///
    /// Mirrors the Java behaviour: if `last_char` is CR, LF, UNDEFINED, or EOF the counter
    /// is accurate; otherwise add 1 to account for the line not yet terminated.
    pub(crate) fn get_line_number(&self) -> u64 {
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

    /// Returns the number of characters consumed so far.
    pub(crate) fn get_position(&self) -> u64 {
        self.position
    }

    /// Returns the number of bytes consumed so far (UTF-8 encoding).
    /// Only meaningful when byte tracking is enabled.
    pub(crate) fn get_bytes_read(&self) -> u64 {
        self.bytes_read
    }

    /// Peek at the next character without consuming it.
    ///
    /// Returns `EOF` at end of stream, otherwise the next character as `i32`.
    pub(crate) fn peek(&mut self) -> Result<i32, CsvError> {
        if let Some(&ch) = self.lookahead.front() {
            return Ok(ch as i32);
        }
        match self.read_stream_char()? {
            None => Ok(EOF),
            Some(ch) => {
                self.lookahead.push_front(ch);
                Ok(ch as i32)
            }
        }
    }

    /// Fill `buf` with the next `buf.len()` characters without consuming them.
    ///
    /// If fewer characters are available the remaining slots are left unchanged.
    /// Mirrors `UnsynchronizedBufferedReader.peek(char[])`.
    pub(crate) fn peek_buf(&mut self, buf: &mut [char]) -> Result<(), CsvError> {
        // Ensure lookahead has enough characters.
        while self.lookahead.len() < buf.len() {
            match self.read_stream_char()? {
                None => break,
                Some(ch) => self.lookahead.push_back(ch),
            }
        }
        for (i, slot) in buf.iter_mut().enumerate() {
            if let Some(&ch) = self.lookahead.get(i) {
                *slot = ch;
            }
        }
        Ok(())
    }

    /// Read the next character, updating all tracking counters.
    ///
    /// Returns `EOF` (-1) at end of stream, otherwise the character cast to `i32`.
    pub(crate) fn read(&mut self) -> Result<i32, CsvError> {
        let current = match self.lookahead.pop_front() {
            Some(ch) => ch as i32,
            None => match self.read_stream_char()? {
                None => EOF,
                Some(ch) => ch as i32,
            },
        };

        // Update line counter — mirrors the Java logic exactly:
        // CR always increments; LF increments unless previous was CR; EOF increments
        // unless previous was CR, LF, or EOF.
        if current == CR as i32
            || (current == LF as i32 && self.last_char != CR as i32)
            || (current == EOF
                && self.last_char != CR as i32
                && self.last_char != LF as i32
                && self.last_char != EOF)
        {
            self.line_number += 1;
        }

        // Byte tracking.
        if self.track_bytes && current != EOF {
            let ch = char::from_u32(current as u32).unwrap_or('\0');
            self.bytes_read += ch.len_utf8() as u64;
        }

        // since_mark tracking is handled in read_stream_char() — chars consumed from
        // lookahead are already accounted for (either in mark_lookahead or since_mark).

        self.last_char = current;
        self.position += 1;
        Ok(current)
    }

    /// Read the next line, stripping the line terminator.
    ///
    /// Handles CR, LF, and CRLF. Returns `None` at EOF.
    /// Sets `last_char` to `EOF` at end-of-stream, otherwise to the last EOL character.
    pub(crate) fn read_line(&mut self) -> Result<Option<String>, CsvError> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let mut buffer = String::with_capacity(64);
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
            if let Some(ch) = char::from_u32(current as u32) {
                buffer.push(ch);
            }
        }
        Ok(Some(buffer))
    }

    /// Save current reader state for a subsequent `reset()`.
    pub(crate) fn mark(&mut self) {
        self.mark_last_char = self.last_char;
        self.mark_line_number = self.line_number;
        self.mark_position = self.position;
        self.mark_bytes_read = self.bytes_read;
        // Snapshot the current lookahead so we can replay after reset.
        self.mark_lookahead = Some(self.lookahead.clone());
        self.since_mark.clear();
        self.marked = true;
    }

    /// Restore the reader to the state saved by the last `mark()`.
    ///
    /// Panics if `mark()` was never called.
    pub(crate) fn reset(&mut self) {
        assert!(self.marked, "reset() called without a prior mark()");
        self.last_char = self.mark_last_char;
        self.line_number = self.mark_line_number;
        self.position = self.mark_position;
        self.bytes_read = self.mark_bytes_read;

        // Restore lookahead from mark snapshot + chars fetched from the stream since then.
        // mark_lookahead holds everything that was in the lookahead at mark() time.
        // since_mark holds only the chars drawn from the *underlying stream* after mark().
        // Together they reconstruct exactly the sequence of characters available at mark time,
        // in order, without double-counting pre-mark peeked characters.
        let mut restored: VecDeque<char> = self.mark_lookahead.take().unwrap_or_default();
        for ch in &self.since_mark {
            restored.push_back(*ch);
        }
        self.lookahead = restored;
        self.since_mark.clear();
        // Keep marked = true so subsequent reads are still tracked.
    }

    // -------------------------------------------------------------------------
    // Internal helpers
    // -------------------------------------------------------------------------

    /// Read one character from the underlying stream and, if marked, record it in since_mark.
    ///
    /// All lookahead-filling paths call this so that since_mark captures every char
    /// fetched from the stream after mark() was called — enabling correct reset().
    fn read_stream_char(&mut self) -> Result<Option<char>, CsvError> {
        let ch = self.read_raw_char()?;
        if self.marked {
            if let Some(c) = ch {
                self.since_mark.push(c);
            }
        }
        Ok(ch)
    }

    /// Read one character from the underlying BufReader (raw, no mark tracking).
    fn read_raw_char(&mut self) -> Result<Option<char>, CsvError> {
        // Read enough bytes for one UTF-8 code point.
        let first = {
            let buf = self.inner.fill_buf().map_err(CsvError::from)?;
            if buf.is_empty() {
                return Ok(None);
            }
            buf[0]
        };
        self.inner.consume(1);

        let ch = if first < 0x80 {
            // ASCII fast path.
            first as char
        } else {
            // Multi-byte UTF-8: determine length from leading byte.
            let extra = if first & 0xE0 == 0xC0 {
                1
            } else if first & 0xF0 == 0xE0 {
                2
            } else if first & 0xF8 == 0xF0 {
                3
            } else {
                return Err(CsvError::new("invalid UTF-8 leading byte"));
            };

            let mut bytes = vec![first; 1 + extra];
            self.inner
                .read_exact(&mut bytes[1..])
                .map_err(CsvError::from)?;

            std::str::from_utf8(&bytes)
                .map_err(|e| CsvError::new(format!("invalid UTF-8 sequence: {e}")))?
                .chars()
                .next()
                .ok_or_else(|| CsvError::new("empty UTF-8 decode"))?
        };

        Ok(Some(ch))
    }
}

/// Close equivalent: set last_char to EOF.
impl<R: Read> Drop for ExtendedBufferedReader<R> {
    fn drop(&mut self) {
        self.last_char = EOF;
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn reader(s: &str) -> ExtendedBufferedReader<Cursor<Vec<u8>>> {
        ExtendedBufferedReader::new(Cursor::new(s.as_bytes().to_vec()))
    }

    // -------------------------------------------------------------------------
    // Initial state
    // -------------------------------------------------------------------------

    #[test]
    fn initial_last_char_is_undefined() {
        let r = reader("hello");
        assert_eq!(r.get_last_char(), UNDEFINED);
    }

    #[test]
    fn initial_position_is_zero() {
        let r = reader("hello");
        assert_eq!(r.get_position(), 0);
    }

    #[test]
    fn initial_line_number_is_zero() {
        let r = reader("hello");
        // last_char == UNDEFINED → line_number returned as-is (0)
        assert_eq!(r.get_line_number(), 0);
    }

    // -------------------------------------------------------------------------
    // Basic read()
    // -------------------------------------------------------------------------

    #[test]
    fn read_single_char() {
        let mut r = reader("a");
        let ch = r.read().unwrap();
        assert_eq!(ch, 'a' as i32);
        assert_eq!(r.get_last_char(), 'a' as i32);
        assert_eq!(r.get_position(), 1);
    }

    #[test]
    fn read_returns_eof_on_empty() {
        let mut r = reader("");
        let ch = r.read().unwrap();
        assert_eq!(ch, EOF);
        assert_eq!(r.get_last_char(), EOF);
    }

    #[test]
    fn read_all_chars_then_eof() {
        let mut r = reader("ab");
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), EOF);
        assert_eq!(r.get_position(), 3);
    }

    // -------------------------------------------------------------------------
    // Line number tracking
    // -------------------------------------------------------------------------

    #[test]
    fn lf_increments_line_number() {
        let mut r = reader("a\nb");
        r.read().unwrap(); // 'a': last_char='a', line_number=0 → get_line_number=0+1=1
        assert_eq!(r.get_line_number(), 1);
        r.read().unwrap(); // '\n': last_char=LF, line_number=1 → get_line_number=1
        assert_eq!(r.get_line_number(), 1);
    }

    #[test]
    fn line_number_after_lf() {
        let mut r = reader("a\nb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\n' — increments line_number to 1
        assert_eq!(r.get_line_number(), 1); // last_char=LF, accurate
    }

    #[test]
    fn line_number_mid_line() {
        let mut r = reader("a\nb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\n'
        r.read().unwrap(); // 'b'
        // last_char='b', not at EOL → line_number(1)+1=2
        assert_eq!(r.get_line_number(), 2);
    }

    #[test]
    fn cr_increments_line_number() {
        let mut r = reader("a\rb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\r'
        assert_eq!(r.get_line_number(), 1);
    }

    #[test]
    fn crlf_counts_as_one_line() {
        let mut r = reader("a\r\nb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\r' → line_number becomes 1
        r.read().unwrap(); // '\n' → last_char was CR, so NO increment; line_number stays 1
        assert_eq!(r.get_line_number(), 1);
    }

    #[test]
    fn multiple_lines() {
        let mut r = reader("a\nb\nc");
        while r.read().unwrap() != EOF {}
        // 'a', '\n', 'b', '\n', 'c', EOF
        // '\n' → line_number=1; '\n' → line_number=2; EOF (last was 'c') → line_number=3
        assert_eq!(r.get_line_number(), 3);
    }

    // -------------------------------------------------------------------------
    // peek()
    // -------------------------------------------------------------------------

    #[test]
    fn peek_does_not_consume() {
        let mut r = reader("ab");
        let p = r.peek().unwrap();
        assert_eq!(p, 'a' as i32);
        assert_eq!(r.get_last_char(), UNDEFINED); // still not read
        assert_eq!(r.get_position(), 0);
        let ch = r.read().unwrap();
        assert_eq!(ch, 'a' as i32);
    }

    #[test]
    fn peek_eof_on_empty() {
        let mut r = reader("");
        assert_eq!(r.peek().unwrap(), EOF);
    }

    #[test]
    fn peek_same_value_on_repeated_calls() {
        let mut r = reader("xyz");
        assert_eq!(r.peek().unwrap(), 'x' as i32);
        assert_eq!(r.peek().unwrap(), 'x' as i32);
    }

    // -------------------------------------------------------------------------
    // peek_buf()
    // -------------------------------------------------------------------------

    #[test]
    fn peek_buf_fills_without_consuming() {
        let mut r = reader("abcd");
        let mut buf = ['\0'; 3];
        r.peek_buf(&mut buf).unwrap();
        assert_eq!(buf, ['a', 'b', 'c']);
        // Should still be able to read 'a' as the first character.
        assert_eq!(r.read().unwrap(), 'a' as i32);
    }

    #[test]
    fn peek_buf_partial_when_stream_shorter() {
        let mut r = reader("ab");
        let mut buf = ['\0'; 5];
        r.peek_buf(&mut buf).unwrap();
        assert_eq!(buf[0], 'a');
        assert_eq!(buf[1], 'b');
        // Remaining slots are untouched.
        assert_eq!(buf[2], '\0');
    }

    // -------------------------------------------------------------------------
    // read_line()
    // -------------------------------------------------------------------------

    #[test]
    fn read_line_simple() {
        let mut r = reader("hello\nworld");
        let line = r.read_line().unwrap().unwrap();
        assert_eq!(line, "hello");
    }

    #[test]
    fn read_line_strips_lf() {
        let mut r = reader("foo\n");
        let line = r.read_line().unwrap().unwrap();
        assert_eq!(line, "foo");
        // EOF follows.
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn read_line_strips_cr() {
        let mut r = reader("bar\r");
        let line = r.read_line().unwrap().unwrap();
        assert_eq!(line, "bar");
    }

    #[test]
    fn read_line_strips_crlf() {
        let mut r = reader("baz\r\n");
        let line = r.read_line().unwrap().unwrap();
        assert_eq!(line, "baz");
    }

    #[test]
    fn read_line_returns_none_at_eof() {
        let mut r = reader("");
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn read_line_multiple_lines() {
        let mut r = reader("one\ntwo\nthree");
        assert_eq!(r.read_line().unwrap().unwrap(), "one");
        assert_eq!(r.read_line().unwrap().unwrap(), "two");
        assert_eq!(r.read_line().unwrap().unwrap(), "three");
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn read_line_empty_line() {
        let mut r = reader("\nhello");
        assert_eq!(r.read_line().unwrap().unwrap(), "");
        assert_eq!(r.read_line().unwrap().unwrap(), "hello");
    }

    // -------------------------------------------------------------------------
    // mark() / reset()
    // -------------------------------------------------------------------------

    #[test]
    fn mark_reset_replays_chars() {
        let mut r = reader("abcdef");
        r.read().unwrap(); // 'a'
        r.mark();
        r.read().unwrap(); // 'b'
        r.read().unwrap(); // 'c'
        r.reset();
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), 'c' as i32);
        assert_eq!(r.read().unwrap(), 'd' as i32);
    }

    #[test]
    fn mark_reset_restores_last_char() {
        let mut r = reader("ab");
        r.read().unwrap(); // 'a' → last_char = 'a'
        r.mark();
        r.read().unwrap(); // 'b' → last_char = 'b'
        r.reset();
        assert_eq!(r.get_last_char(), 'a' as i32);
    }

    #[test]
    fn mark_reset_restores_position() {
        let mut r = reader("abc");
        r.read().unwrap(); // position=1
        r.mark();
        r.read().unwrap(); // position=2
        r.reset();
        assert_eq!(r.get_position(), 1);
    }

    #[test]
    fn mark_reset_after_peek_no_double_count() {
        // Regression: peek() before mark() must not duplicate the peeked char on reset().
        let mut r = reader("abcd");
        let p = r.peek().unwrap(); // peek 'a' into lookahead; does NOT consume
        assert_eq!(p, 'a' as i32);
        r.mark(); // snapshot: mark_lookahead=['a'], since_mark=[]
        let ch1 = r.read().unwrap(); // 'a' — from lookahead
        assert_eq!(ch1, 'a' as i32);
        let ch2 = r.read().unwrap(); // 'b' — from stream; since_mark=['b']
        assert_eq!(ch2, 'b' as i32);
        r.reset();
        // After reset: lookahead = mark_lookahead['a'] + since_mark['b'] = ['a','b']
        // Reading should replay 'a', 'b', then continue with 'c', 'd'.
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), 'c' as i32);
        assert_eq!(r.read().unwrap(), 'd' as i32);
        assert_eq!(r.read().unwrap(), EOF);
    }

    #[test]
    fn mark_reset_peek_only_no_subsequent_read() {
        // peek() into lookahead, mark(), reset() without any reads between — should replay correctly.
        let mut r = reader("xyz");
        r.peek().unwrap(); // 'x' in lookahead
        r.mark();
        r.reset();
        // lookahead restored to ['x']; 'y','z' still in stream
        assert_eq!(r.read().unwrap(), 'x' as i32);
        assert_eq!(r.read().unwrap(), 'y' as i32);
        assert_eq!(r.read().unwrap(), 'z' as i32);
    }

    #[test]
    fn mark_reset_restores_line_number() {
        let mut r = reader("a\nb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\n' → line_number=1
        r.mark();
        r.read().unwrap(); // 'b'
        r.reset();
        assert_eq!(r.line_number, 1);
    }

    // -------------------------------------------------------------------------
    // Byte tracking
    // -------------------------------------------------------------------------

    #[test]
    fn byte_tracking_ascii() {
        let mut r = ExtendedBufferedReader::with_byte_tracking(
            Cursor::new(b"abc".to_vec()),
            true,
        );
        r.read().unwrap();
        r.read().unwrap();
        r.read().unwrap();
        assert_eq!(r.get_bytes_read(), 3);
    }

    #[test]
    fn byte_tracking_utf8_multibyte() {
        // '€' is 3 bytes in UTF-8.
        let s = "€";
        let mut r = ExtendedBufferedReader::with_byte_tracking(
            Cursor::new(s.as_bytes().to_vec()),
            true,
        );
        r.read().unwrap();
        assert_eq!(r.get_bytes_read(), 3);
    }

    #[test]
    fn byte_tracking_disabled() {
        let mut r = reader("hello");
        r.read().unwrap();
        r.read().unwrap();
        assert_eq!(r.get_bytes_read(), 0); // no tracking
    }

    // -------------------------------------------------------------------------
    // Edge cases
    // -------------------------------------------------------------------------

    #[test]
    fn read_after_eof_stays_eof() {
        let mut r = reader("");
        assert_eq!(r.read().unwrap(), EOF);
        assert_eq!(r.read().unwrap(), EOF);
    }

    #[test]
    fn peek_then_read_agrees() {
        let mut r = reader("z");
        let p = r.peek().unwrap();
        let ch = r.read().unwrap();
        assert_eq!(p, ch);
    }
}
