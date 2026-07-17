use std::collections::VecDeque;
use std::io::{self, BufRead};

use crate::constants::{CR, LF, UNDEFINED};
use crate::io_utils::EOF;

/// A buffered reader that tracks position, line number, and last character read.
/// Supports single-character look-ahead via [`peek`] and mark/reset semantics.
///
/// Direct port of `org.apache.commons.csv.ExtendedBufferedReader`.
pub(crate) struct ExtendedBufferedReader<R: BufRead> {
    inner: R,
    /// Chars waiting to be consumed: lookahead or mark-replay chars.
    pending: VecDeque<i32>,
    /// The last char returned by read(); UNDEFINED until first read, EOF after stream ends.
    last_char: i32,
    /// Count of EOLs (CR / LF / CRLF) seen so far.
    line_number: u64,
    /// Number of chars consumed (position in the character stream).
    position: u64,
    /// Saved state for mark().
    mark: Option<MarkState>,
}

struct MarkState {
    last_char: i32,
    line_number: u64,
    position: u64,
    /// Characters read after mark() was set; replayed on reset().
    recorded: Vec<i32>,
}

impl<R: BufRead> ExtendedBufferedReader<R> {
    pub(crate) fn new(reader: R) -> Self {
        Self {
            inner: reader,
            pending: VecDeque::new(),
            last_char: UNDEFINED,
            line_number: 0,
            position: 0,
            mark: None,
        }
    }

    /// Returns the last character returned by `read()` as an i32.
    /// Returns `UNDEFINED` before any read, `EOF` after stream ends.
    pub(crate) fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number.
    ///
    /// Mirrors Java: if `lastChar` is CR, LF, UNDEFINED, or EOF the counter is
    /// accurate; otherwise add 1 to account for the in-progress line.
    pub(crate) fn get_line_number(&self) -> u64 {
        let lc = self.last_char;
        if lc == CR as i32 || lc == LF as i32 || lc == UNDEFINED || lc == EOF {
            self.line_number
        } else {
            self.line_number + 1
        }
    }

    /// Returns the number of characters consumed so far.
    pub(crate) fn get_position(&self) -> u64 {
        self.position
    }

    /// Bytes-read is not tracked in this Rust port (no charset encoder).
    /// Always returns 0 to satisfy callers that only conditionally inspect it.
    pub(crate) fn get_bytes_read(&self) -> u64 {
        0
    }

    /// Reads the next character without advancing the stream state.
    /// Returns `EOF` at end of stream.
    pub(crate) fn peek(&mut self) -> io::Result<i32> {
        if self.pending.is_empty() {
            let ch = self.read_from_inner()?;
            self.pending.push_back(ch);
        }
        Ok(*self.pending.front().unwrap())
    }

    /// Reads the next character, updating position/line tracking.
    /// Returns `EOF` at end of stream.
    pub(crate) fn read(&mut self) -> io::Result<i32> {
        let current = if let Some(ch) = self.pending.pop_front() {
            ch
        } else {
            self.read_from_inner()?
        };

        // Line-counting logic: mirrors Java operator-precedence exactly.
        // Java: current == CR
        //     || current == LF && lastChar != CR
        //     || current == EOF && lastChar != CR && lastChar != LF && lastChar != EOF
        let lc = self.last_char;
        if current == CR as i32
            || current == LF as i32 && lc != CR as i32
            || current == EOF && lc != CR as i32 && lc != LF as i32 && lc != EOF
        {
            self.line_number += 1;
        }

        self.last_char = current;
        self.position += 1;

        if let Some(ref mut ms) = self.mark {
            ms.recorded.push(current);
        }

        Ok(current)
    }

    /// Bulk-reads up to `length` characters into `buf[offset..]`.
    /// Returns number of chars read, or `EOF` (-1) at end of stream (matching Java).
    pub(crate) fn read_chars(&mut self, buf: &mut [char], offset: usize, length: usize) -> io::Result<i32> {
        if length == 0 {
            return Ok(0);
        }
        let mut count = 0usize;
        while count < length {
            match self.read()? {
                EOF => {
                    if count == 0 {
                        return Ok(EOF);
                    }
                    break;
                }
                ch => {
                    buf[offset + count] = char::from_u32(ch as u32).unwrap_or('\u{FFFD}');
                    count += 1;
                }
            }
        }
        Ok(count as i32)
    }

    /// Reads the next line, dropping line terminators.
    /// Returns `None` at EOF; otherwise the line contents (may be empty string).
    ///
    /// Mirrors `ExtendedBufferedReader.readLine()`:
    /// - If peek() == EOF, return None.
    /// - Read chars; on CR peek ahead and consume a following LF.
    /// - Stop on CR, LF, or EOF.
    pub(crate) fn read_line(&mut self) -> io::Result<Option<String>> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let mut buf = String::new();
        loop {
            let current = self.read()?;
            if current == CR as i32 {
                if self.peek()? == LF as i32 {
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

    /// Saves the current stream state.  A subsequent `reset()` will replay all
    /// characters read between `mark()` and `reset()`.
    ///
    /// Any pending lookahead chars (from a prior `peek()`) are preserved — they
    /// will be re-delivered before reading from the inner stream again.
    pub(crate) fn mark(&mut self) {
        // Pending chars haven't been "consumed" by `read()` yet (stats not updated),
        // so we keep them in `pending` and capture a snapshot of the pre-peek stats.
        // On reset() we restore stats AND prepend the recorded chars to pending.
        self.mark = Some(MarkState {
            last_char: self.last_char,
            line_number: self.line_number,
            position: self.position,
            recorded: Vec::new(),
        });
    }

    /// Restores the stream to the state at the last `mark()` call.
    /// Panics if `mark()` was never called.
    pub(crate) fn reset(&mut self) -> io::Result<()> {
        let ms = self.mark.take().expect("reset() called without prior mark()");
        self.last_char = ms.last_char;
        self.line_number = ms.line_number;
        self.position = ms.position;
        // Prepend recorded chars before any remaining lookahead in `pending`.
        let mut new_pending: VecDeque<i32> = ms.recorded.into_iter().collect();
        new_pending.extend(self.pending.drain(..));
        self.pending = new_pending;
        Ok(())
    }

    // --- internal helpers ---

    fn read_from_inner(&mut self) -> io::Result<i32> {
        let buf = self.inner.fill_buf()?;
        if buf.is_empty() {
            return Ok(EOF);
        }
        // We read UTF-8 bytes; we need to decode the first character.
        // Build a small buffer to decode.
        let first = buf[0];
        let char_len = utf8_char_width(first);
        if char_len == 0 {
            // Invalid UTF-8 lead byte — consume one byte, return replacement.
            self.inner.consume(1);
            return Ok('\u{FFFD}' as i32);
        }
        if buf.len() < char_len {
            // Partial char in buffer — need more data.
            // Collect available bytes and try to read more.
            let mut tmp = [0u8; 4];
            tmp[..buf.len()].copy_from_slice(buf);
            let have = buf.len();
            self.inner.consume(have);
            let rest = &mut tmp[have..char_len];
            self.inner.read_exact(rest)?;
            let s = std::str::from_utf8(&tmp[..char_len])
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            return Ok(s.chars().next().unwrap() as i32);
        }
        let ch_bytes = &buf[..char_len];
        let s = std::str::from_utf8(ch_bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let ch = s.chars().next().unwrap();
        self.inner.consume(char_len);
        Ok(ch as i32)
    }
}

/// Returns the expected byte-length of a UTF-8 character given its leading byte.
/// Returns 0 for invalid lead bytes.
fn utf8_char_width(b: u8) -> usize {
    match b {
        0x00..=0x7F => 1,
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;

    fn make_reader(s: &str) -> ExtendedBufferedReader<BufReader<&[u8]>> {
        ExtendedBufferedReader::new(BufReader::new(s.as_bytes()))
    }

    // -----------------------------------------------------------------------
    // Initial state
    // -----------------------------------------------------------------------

    #[test]
    fn initial_last_char_is_undefined() {
        let r = make_reader("hello");
        assert_eq!(r.get_last_char(), UNDEFINED);
    }

    #[test]
    fn initial_position_is_zero() {
        let r = make_reader("abc");
        assert_eq!(r.get_position(), 0);
    }

    #[test]
    fn initial_line_number_is_zero_when_undefined() {
        let r = make_reader("abc");
        // lastChar == UNDEFINED → counter is accurate (0), but getLineNumber adds 0
        assert_eq!(r.get_line_number(), 0);
    }

    // -----------------------------------------------------------------------
    // Basic read()
    // -----------------------------------------------------------------------

    #[test]
    fn read_single_char() {
        let mut r = make_reader("A");
        assert_eq!(r.read().unwrap(), 'A' as i32);
    }

    #[test]
    fn read_updates_last_char() {
        let mut r = make_reader("XY");
        r.read().unwrap();
        assert_eq!(r.get_last_char(), 'X' as i32);
        r.read().unwrap();
        assert_eq!(r.get_last_char(), 'Y' as i32);
    }

    #[test]
    fn read_updates_position() {
        let mut r = make_reader("ABCD");
        for i in 1..=4u64 {
            r.read().unwrap();
            assert_eq!(r.get_position(), i);
        }
    }

    #[test]
    fn read_eof_on_empty_input() {
        let mut r = make_reader("");
        assert_eq!(r.read().unwrap(), EOF);
    }

    #[test]
    fn read_eof_after_exhausting_input() {
        let mut r = make_reader("a");
        r.read().unwrap();
        assert_eq!(r.read().unwrap(), EOF);
    }

    #[test]
    fn read_eof_sets_last_char_to_eof() {
        let mut r = make_reader("a");
        r.read().unwrap();
        r.read().unwrap(); // EOF
        assert_eq!(r.get_last_char(), EOF);
    }

    // -----------------------------------------------------------------------
    // Line number tracking
    // -----------------------------------------------------------------------

    #[test]
    fn line_number_after_lf() {
        let mut r = make_reader("a\nb");
        r.read().unwrap(); // 'a'
        assert_eq!(r.get_line_number(), 1); // mid-line → lineNumber(0)+1
        r.read().unwrap(); // '\n'
        assert_eq!(r.get_line_number(), 1); // after LF, counter is 1, accurate
    }

    #[test]
    fn line_number_after_cr() {
        let mut r = make_reader("a\rb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\r'
        assert_eq!(r.get_line_number(), 1);
    }

    #[test]
    fn line_number_crlf_counts_as_one() {
        let mut r = make_reader("a\r\nb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\r'
        r.read().unwrap(); // '\n' — lastChar was CR, so no extra increment
        assert_eq!(r.get_line_number(), 1);
    }

    #[test]
    fn line_number_multiple_lines() {
        let mut r = make_reader("a\nb\nc");
        // consume all
        while r.read().unwrap() != EOF {}
        // EOF after 'c' (not after CR/LF) → lineNumber increments for 'a\n','b\n' = 2 + in progress
        // Actually: 'a'→ no incr, '\n'→incr(1), 'b'→no, '\n'→incr(2), 'c'→no, EOF→incr(3)
        // getLineNumber with lastChar==EOF returns lineNumber=3
        assert_eq!(r.get_line_number(), 3);
    }

    #[test]
    fn line_number_mid_line_adds_one() {
        let mut r = make_reader("hello");
        r.read().unwrap(); // 'h'
        // lastChar='h' (not CR/LF/UNDEFINED/EOF) → lineNumber(0)+1 = 1
        assert_eq!(r.get_line_number(), 1);
    }

    // -----------------------------------------------------------------------
    // peek()
    // -----------------------------------------------------------------------

    #[test]
    fn peek_returns_next_char_without_consuming() {
        let mut r = make_reader("AB");
        assert_eq!(r.peek().unwrap(), 'A' as i32);
        assert_eq!(r.get_position(), 0); // not consumed
        assert_eq!(r.get_last_char(), UNDEFINED);
    }

    #[test]
    fn peek_then_read_returns_same_char() {
        let mut r = make_reader("Z");
        let p = r.peek().unwrap();
        let c = r.read().unwrap();
        assert_eq!(p, c);
    }

    #[test]
    fn peek_at_eof() {
        let mut r = make_reader("");
        assert_eq!(r.peek().unwrap(), EOF);
    }

    #[test]
    fn double_peek_returns_same_value() {
        let mut r = make_reader("X");
        assert_eq!(r.peek().unwrap(), r.peek().unwrap());
    }

    // -----------------------------------------------------------------------
    // read_chars()
    // -----------------------------------------------------------------------

    #[test]
    fn read_chars_fills_buffer() {
        let mut r = make_reader("hello");
        let mut buf = vec!['\0'; 5];
        let n = r.read_chars(&mut buf, 0, 5).unwrap();
        assert_eq!(n, 5);
        assert_eq!(buf.iter().collect::<String>(), "hello");
    }

    #[test]
    fn read_chars_partial_read() {
        let mut r = make_reader("abc");
        let mut buf = vec!['\0'; 5];
        let n = r.read_chars(&mut buf, 0, 5).unwrap();
        assert_eq!(n, 3);
        assert_eq!(&buf[..3].iter().collect::<String>(), "abc");
    }

    #[test]
    fn read_chars_eof_on_empty() {
        let mut r = make_reader("");
        let mut buf = vec!['\0'; 4];
        let n = r.read_chars(&mut buf, 0, 4).unwrap();
        assert_eq!(n, EOF);
    }

    #[test]
    fn read_chars_zero_length_returns_zero() {
        let mut r = make_reader("data");
        let mut buf = vec!['\0'; 4];
        let n = r.read_chars(&mut buf, 0, 0).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn read_chars_with_offset() {
        let mut r = make_reader("XY");
        let mut buf = vec!['\0'; 4];
        let n = r.read_chars(&mut buf, 2, 2).unwrap();
        assert_eq!(n, 2);
        assert_eq!(buf[2], 'X');
        assert_eq!(buf[3], 'Y');
    }

    // -----------------------------------------------------------------------
    // read_line()
    // -----------------------------------------------------------------------

    #[test]
    fn read_line_simple() {
        let mut r = make_reader("hello\nworld");
        assert_eq!(r.read_line().unwrap(), Some("hello".to_string()));
    }

    #[test]
    fn read_line_cr() {
        let mut r = make_reader("foo\rbar");
        assert_eq!(r.read_line().unwrap(), Some("foo".to_string()));
    }

    #[test]
    fn read_line_crlf_consumed_as_one() {
        let mut r = make_reader("line\r\nnext");
        assert_eq!(r.read_line().unwrap(), Some("line".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("next".to_string()));
    }

    #[test]
    fn read_line_eof_returns_none() {
        let mut r = make_reader("");
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn read_line_empty_line() {
        let mut r = make_reader("\nhello");
        assert_eq!(r.read_line().unwrap(), Some("".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("hello".to_string()));
    }

    #[test]
    fn read_line_trailing_lf() {
        let mut r = make_reader("last\n");
        assert_eq!(r.read_line().unwrap(), Some("last".to_string()));
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn read_line_multiple_lines() {
        let mut r = make_reader("a\nb\nc");
        assert_eq!(r.read_line().unwrap(), Some("a".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("b".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("c".to_string()));
        assert_eq!(r.read_line().unwrap(), None);
    }

    // -----------------------------------------------------------------------
    // mark() / reset()
    // -----------------------------------------------------------------------

    #[test]
    fn mark_reset_replays_chars() {
        let mut r = make_reader("ABCD");
        r.read().unwrap(); // 'A'
        r.mark();
        r.read().unwrap(); // 'B'
        r.read().unwrap(); // 'C'
        r.reset().unwrap();
        assert_eq!(r.read().unwrap(), 'B' as i32);
        assert_eq!(r.read().unwrap(), 'C' as i32);
        assert_eq!(r.read().unwrap(), 'D' as i32);
    }

    #[test]
    fn mark_reset_restores_position() {
        let mut r = make_reader("ABCD");
        r.read().unwrap(); // pos=1
        r.mark();
        r.read().unwrap(); // pos=2
        r.read().unwrap(); // pos=3
        r.reset().unwrap();
        assert_eq!(r.get_position(), 1);
    }

    #[test]
    fn mark_reset_restores_last_char() {
        let mut r = make_reader("XYZ");
        r.read().unwrap(); // 'X'
        r.mark();
        r.read().unwrap(); // 'Y'
        r.reset().unwrap();
        assert_eq!(r.get_last_char(), 'X' as i32);
    }

    #[test]
    fn mark_reset_restores_line_number() {
        let mut r = make_reader("a\nb\nc");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\n'  → lineNumber=1
        r.mark();
        r.read().unwrap(); // 'b'
        r.read().unwrap(); // '\n'  → lineNumber=2
        r.reset().unwrap();
        // After reset, lineNumber is back to 1 (at the mark point)
        assert_eq!(r.line_number, 1);
    }

    #[test]
    fn peek_after_mark_reset_is_correct() {
        let mut r = make_reader("PQR");
        r.mark();
        let p = r.peek().unwrap();
        assert_eq!(p, 'P' as i32);
        r.read().unwrap();
        r.reset().unwrap();
        assert_eq!(r.peek().unwrap(), 'P' as i32);
    }

    // -----------------------------------------------------------------------
    // get_line_number() semantics
    // -----------------------------------------------------------------------

    #[test]
    fn get_line_number_at_start_is_zero() {
        let r = make_reader("text");
        assert_eq!(r.get_line_number(), 0);
    }

    #[test]
    fn get_line_number_after_eof_counts_trailing_line() {
        let mut r = make_reader("hello");
        while r.read().unwrap() != EOF {}
        // After EOF on a non-terminated line: lineNumber is 1, lastChar==EOF → accurate
        assert_eq!(r.get_line_number(), 1);
    }

    // -----------------------------------------------------------------------
    // Unicode
    // -----------------------------------------------------------------------

    #[test]
    fn read_unicode_multibyte() {
        // é is U+00E9, encoded as 2 bytes in UTF-8
        let mut r = make_reader("é");
        let ch = r.read().unwrap();
        assert_eq!(ch, 'é' as i32);
    }

    #[test]
    fn read_emoji_surrogate_pair_equivalent() {
        // 😀 is U+1F600, 4 bytes UTF-8
        let mut r = make_reader("😀");
        let ch = r.read().unwrap();
        assert_eq!(ch, '😀' as i32);
    }
}
