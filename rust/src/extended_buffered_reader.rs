use std::collections::VecDeque;
use std::io::{self, BufRead};

use crate::constants::{CR, LF, UNDEFINED};

/// EOF sentinel matching Java's IOUtils.EOF = -1.
const EOF: i32 = -1;

struct MarkState {
    last_char: i32,
    line_number: u64,
    position: u64,
    /// Characters consumed via `read()` since the mark was set.
    recorded: VecDeque<char>,
}

/// Buffered reader with single-char lookahead, last-char tracking, and
/// line/position counting. Ports `ExtendedBufferedReader.java`.
pub(crate) struct ExtendedBufferedReader<R: BufRead> {
    reader: R,
    /// Last character returned by `read()`, or UNDEFINED / EOF.
    last_char: i32,
    /// Count of line terminators (CR, LF, CRLF) seen so far.
    line_number: u64,
    /// Total characters consumed via `read()`.
    position: u64,
    /// Characters read from the underlying reader but not yet logically consumed
    /// (populated by `look_ahead()` and re-populated on `reset()`).
    replay_buf: VecDeque<char>,
    /// Saved state when a mark is active.
    mark_state: Option<MarkState>,
}

impl<R: BufRead> ExtendedBufferedReader<R> {
    pub(crate) fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            reader,
            last_char: UNDEFINED,
            line_number: 0,
            position: 0,
            replay_buf: VecDeque::new(),
            mark_state: None,
        }
    }

    /// Reads one UTF-8 character directly from the underlying reader without
    /// updating any tracking state.
    fn read_raw_char(&mut self) -> io::Result<Option<char>> {
        let first = {
            let buf = self.reader.fill_buf()?;
            if buf.is_empty() {
                return Ok(None);
            }
            buf[0]
        };
        self.reader.consume(1);

        if first < 0x80 {
            return Ok(Some(first as char));
        }

        let n_extra: usize = if first < 0xE0 { 1 } else if first < 0xF0 { 2 } else { 3 };

        let mut bytes = [0u8; 4];
        bytes[0] = first;
        for i in 1..=n_extra {
            let b = {
                let buf = self.reader.fill_buf()?;
                if buf.is_empty() {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "truncated UTF-8 sequence",
                    ));
                }
                buf[0]
            };
            self.reader.consume(1);
            bytes[i] = b;
        }

        let s = std::str::from_utf8(&bytes[..=n_extra])
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        Ok(s.chars().next())
    }

    /// Reads the next character, updates tracking state, and returns it as an
    /// `i32`. Returns `EOF` (-1) at end of stream.
    pub(crate) fn read(&mut self) -> io::Result<i32> {
        let ch = if let Some(c) = self.replay_buf.pop_front() {
            Some(c)
        } else {
            self.read_raw_char()?
        };

        let current: i32 = match ch {
            None => EOF,
            Some(c) => c as i32,
        };

        let lc = self.last_char;
        if current == CR as i32
            || (current == LF as i32 && lc != CR as i32)
            || (current == EOF && lc != CR as i32 && lc != LF as i32 && lc != EOF)
        {
            self.line_number += 1;
        }

        self.last_char = current;
        self.position += 1;

        if let Some(ref mut state) = self.mark_state {
            if let Some(c) = ch {
                state.recorded.push_back(c);
            }
        }

        Ok(current)
    }

    /// Returns the next character without consuming it or updating tracking state.
    /// Returns `EOF` (-1) at end of stream.
    pub(crate) fn look_ahead(&mut self) -> io::Result<i32> {
        if let Some(&c) = self.replay_buf.front() {
            return Ok(c as i32);
        }
        match self.read_raw_char()? {
            None => Ok(EOF),
            Some(c) => {
                self.replay_buf.push_front(c);
                Ok(c as i32)
            }
        }
    }

    /// Returns the last character that was returned by `read()`.
    /// Returns `UNDEFINED` (-2) if no character has been read yet, or
    /// `EOF` (-1) after the stream is exhausted.
    pub(crate) fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current 1-based line number.
    ///
    /// If the last character consumed was a line terminator (CR/LF), EOF, or
    /// nothing has been read yet, returns the count of completed lines.
    /// Otherwise adds 1 to account for the in-progress line.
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

    /// Returns the total number of characters consumed via `read()`.
    pub(crate) fn get_position(&self) -> u64 {
        self.position
    }

    /// Saves the current tracking state so that `reset()` can restore it.
    pub(crate) fn mark(&mut self) {
        self.mark_state = Some(MarkState {
            last_char: self.last_char,
            line_number: self.line_number,
            position: self.position,
            recorded: VecDeque::new(),
        });
    }

    /// Restores the tracking state to the point where `mark()` was last called
    /// and replays all characters consumed since then.
    pub(crate) fn reset(&mut self) {
        if let Some(state) = self.mark_state.take() {
            self.last_char = state.last_char;
            self.line_number = state.line_number;
            self.position = state.position;
            // Recorded chars come first; any existing replay_buf chars follow.
            let mut new_replay = state.recorded;
            new_replay.extend(self.replay_buf.drain(..));
            self.replay_buf = new_replay;
        }
    }

    /// Reads and returns the next line, stripping the line terminator(s).
    /// Returns `None` at end of stream.
    pub(crate) fn read_line(&mut self) -> io::Result<Option<String>> {
        if self.look_ahead()? == EOF {
            return Ok(None);
        }
        let mut buf = String::new();
        loop {
            let current = self.read()?;
            if current == CR as i32 && self.look_ahead()? == LF as i32 {
                self.read()?;
            }
            if current == EOF || current == LF as i32 || current == CR as i32 {
                break;
            }
            if let Some(c) = char::from_u32(current as u32) {
                buf.push(c);
            }
        }
        Ok(Some(buf))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_reader(s: &str) -> ExtendedBufferedReader<Cursor<Vec<u8>>> {
        ExtendedBufferedReader::new(Cursor::new(s.as_bytes().to_vec()))
    }

    // ---- initial state ----

    #[test]
    fn initial_last_char_is_undefined() {
        let r = make_reader("a");
        assert_eq!(r.get_last_char(), UNDEFINED);
    }

    #[test]
    fn initial_line_number_is_zero() {
        let r = make_reader("a");
        assert_eq!(r.get_line_number(), 0);
    }

    #[test]
    fn initial_position_is_zero() {
        let r = make_reader("a");
        assert_eq!(r.get_position(), 0);
    }

    // ---- basic read ----

    #[test]
    fn read_single_char() {
        let mut r = make_reader("a");
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.get_last_char(), 'a' as i32);
    }

    #[test]
    fn read_returns_eof_on_empty_input() {
        let mut r = make_reader("");
        assert_eq!(r.read().unwrap(), EOF);
        assert_eq!(r.get_last_char(), EOF);
    }

    #[test]
    fn read_eof_after_content() {
        let mut r = make_reader("x");
        r.read().unwrap();
        assert_eq!(r.read().unwrap(), EOF);
    }

    #[test]
    fn read_updates_position() {
        let mut r = make_reader("ab");
        r.read().unwrap();
        assert_eq!(r.get_position(), 1);
        r.read().unwrap();
        assert_eq!(r.get_position(), 2);
    }

    // ---- look_ahead ----

    #[test]
    fn look_ahead_returns_next_char_without_consuming() {
        let mut r = make_reader("ab");
        assert_eq!(r.look_ahead().unwrap(), 'a' as i32);
        // last_char and position unchanged
        assert_eq!(r.get_last_char(), UNDEFINED);
        assert_eq!(r.get_position(), 0);
        // read still returns 'a'
        assert_eq!(r.read().unwrap(), 'a' as i32);
    }

    #[test]
    fn look_ahead_returns_eof_on_empty() {
        let mut r = make_reader("");
        assert_eq!(r.look_ahead().unwrap(), EOF);
    }

    #[test]
    fn look_ahead_twice_returns_same_char() {
        let mut r = make_reader("z");
        assert_eq!(r.look_ahead().unwrap(), 'z' as i32);
        assert_eq!(r.look_ahead().unwrap(), 'z' as i32);
    }

    #[test]
    fn look_ahead_after_read() {
        let mut r = make_reader("ab");
        r.read().unwrap(); // reads 'a'
        assert_eq!(r.look_ahead().unwrap(), 'b' as i32);
    }

    // ---- line number tracking ----

    #[test]
    fn lf_increments_line_number() {
        let mut r = make_reader("a\nb");
        r.read().unwrap(); // 'a'
        assert_eq!(r.get_line_number(), 1); // in-progress line 1
        r.read().unwrap(); // '\n' -> lineNumber=1, lastChar=LF
        assert_eq!(r.get_line_number(), 1); // completed line 1
        r.read().unwrap(); // 'b'
        assert_eq!(r.get_line_number(), 2); // in-progress line 2
    }

    #[test]
    fn cr_increments_line_number() {
        let mut r = make_reader("a\rb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\r' -> lineNumber=1
        assert_eq!(r.get_line_number(), 1);
    }

    #[test]
    fn crlf_counts_as_one_line() {
        let mut r = make_reader("a\r\nb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\r' -> lineNumber=1
        r.read().unwrap(); // '\n': lastChar==CR so no increment
        assert_eq!(r.get_line_number(), 1); // still line 1
        r.read().unwrap(); // 'b'
        assert_eq!(r.get_line_number(), 2);
    }

    #[test]
    fn two_lf_count_two_lines() {
        let mut r = make_reader("\n\n");
        r.read().unwrap(); // '\n' -> line 1
        r.read().unwrap(); // '\n' -> line 2
        assert_eq!(r.get_line_number(), 2);
    }

    #[test]
    fn eof_without_trailing_newline_counts_last_line() {
        let mut r = make_reader("abc");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // 'b'
        r.read().unwrap(); // 'c', lineNumber=0
        assert_eq!(r.get_line_number(), 1); // +1 because lastChar is regular
        r.read().unwrap(); // EOF -> lineNumber=1
        assert_eq!(r.get_line_number(), 1);
    }

    #[test]
    fn line_number_with_trailing_newline() {
        let mut r = make_reader("a\n");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\n' -> lineNumber=1
        r.read().unwrap(); // EOF: lastChar==LF -> no extra increment
        assert_eq!(r.get_line_number(), 1);
    }

    // ---- mark / reset ----

    #[test]
    fn mark_reset_replays_read_chars() {
        let mut r = make_reader("abcd");
        r.read().unwrap(); // 'a'
        r.mark();
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), 'c' as i32);
        r.reset();
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), 'c' as i32);
        assert_eq!(r.read().unwrap(), 'd' as i32);
    }

    #[test]
    fn reset_restores_last_char() {
        let mut r = make_reader("abc");
        r.read().unwrap(); // 'a'
        r.mark();
        r.read().unwrap(); // 'b'
        r.reset();
        assert_eq!(r.get_last_char(), 'a' as i32);
    }

    #[test]
    fn reset_restores_position() {
        let mut r = make_reader("abc");
        r.read().unwrap(); // pos=1
        r.mark();
        r.read().unwrap(); // pos=2
        r.read().unwrap(); // pos=3
        r.reset();
        assert_eq!(r.get_position(), 1);
    }

    #[test]
    fn reset_restores_line_number() {
        let mut r = make_reader("a\nb\nc");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\n', lineNumber=1
        r.mark();
        r.read().unwrap(); // 'b'
        r.read().unwrap(); // '\n', lineNumber=2
        r.reset();
        assert_eq!(r.get_line_number(), 1);
    }

    #[test]
    fn look_ahead_before_mark_then_reset() {
        let mut r = make_reader("abc");
        assert_eq!(r.look_ahead().unwrap(), 'a' as i32); // 'a' in replay_buf
        r.mark();
        r.read().unwrap(); // 'a' from replay_buf, recorded
        r.read().unwrap(); // 'b', recorded
        r.reset();
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), 'c' as i32);
    }

    #[test]
    fn look_ahead_after_mark_then_reset() {
        let mut r = make_reader("abc");
        r.mark();
        r.read().unwrap(); // 'a', recorded
        assert_eq!(r.look_ahead().unwrap(), 'b' as i32); // 'b' in replay_buf, NOT recorded
        r.reset();
        // After reset: recorded=['a'], replay_buf=['b'] -> new replay=['a','b']
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.read().unwrap(), 'c' as i32);
    }

    #[test]
    fn mark_without_reads_reset_is_noop_on_content() {
        let mut r = make_reader("abc");
        r.mark();
        r.reset();
        assert_eq!(r.read().unwrap(), 'a' as i32);
    }

    // ---- read_line ----

    #[test]
    fn read_line_lf() {
        let mut r = make_reader("hello\nworld");
        assert_eq!(r.read_line().unwrap(), Some("hello".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("world".to_string()));
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn read_line_cr() {
        let mut r = make_reader("foo\rbar");
        assert_eq!(r.read_line().unwrap(), Some("foo".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("bar".to_string()));
    }

    #[test]
    fn read_line_crlf() {
        let mut r = make_reader("one\r\ntwo\r\n");
        assert_eq!(r.read_line().unwrap(), Some("one".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("two".to_string()));
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn read_line_empty_input() {
        let mut r = make_reader("");
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn read_line_no_trailing_newline() {
        let mut r = make_reader("abc");
        assert_eq!(r.read_line().unwrap(), Some("abc".to_string()));
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn read_line_empty_lines() {
        let mut r = make_reader("\n\n");
        assert_eq!(r.read_line().unwrap(), Some("".to_string()));
        assert_eq!(r.read_line().unwrap(), Some("".to_string()));
        assert_eq!(r.read_line().unwrap(), None);
    }

    #[test]
    fn read_line_updates_line_number() {
        let mut r = make_reader("a\nb\nc");
        r.read_line().unwrap();
        assert_eq!(r.get_line_number(), 1);
        r.read_line().unwrap();
        assert_eq!(r.get_line_number(), 2);
    }

    // ---- edge cases ----

    #[test]
    fn multiple_eof_reads_do_not_increment_line_number() {
        let mut r = make_reader("x");
        r.read().unwrap(); // 'x', lineNumber=0, lastChar='x'
        r.read().unwrap(); // EOF, lineNumber=1 (last line without newline)
        r.read().unwrap(); // EOF again, lastChar already EOF -> no increment
        assert_eq!(r.get_line_number(), 1);
    }

    #[test]
    fn position_increments_on_eof() {
        let mut r = make_reader("a");
        r.read().unwrap(); // 'a', pos=1
        r.read().unwrap(); // EOF, pos=2
        assert_eq!(r.get_position(), 2);
    }
}
