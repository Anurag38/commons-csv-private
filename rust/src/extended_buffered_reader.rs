use std::io::{BufRead, BufReader, Read};

use crate::constants::{CR, END_OF_STREAM, LF, UNDEFINED};
use crate::error::CsvError;

/// Port of Java's `ExtendedBufferedReader`.
///
/// Wraps any `Read` in a `BufReader` and provides:
/// - single-char lookahead (`look_ahead`) without consuming
/// - EOL counting (CR, LF not preceded by CR — CRLF counts once)
/// - character position tracking
/// - `last_char` sentinel (`UNDEFINED` before first read, `END_OF_STREAM` at EOF)
pub(crate) struct ExtendedBufferedReader<R: Read> {
    reader: BufReader<R>,
    /// last char returned by read_char() — UNDEFINED before first read, END_OF_STREAM at EOF
    last_char: i32,
    /// number of EOLs seen (CR, standalone LF, readLine() calls each count once)
    eol_counter: u64,
    /// total characters consumed by read_char()
    position: u64,
    /// buffered lookahead character (set by look_ahead(), consumed by read_char())
    peeked: Option<i32>,
    closed: bool,
}

impl<R: Read> ExtendedBufferedReader<R> {
    pub(crate) fn new(reader: R) -> Self {
        Self {
            reader: BufReader::new(reader),
            last_char: UNDEFINED,
            eol_counter: 0,
            position: 0,
            peeked: None,
            closed: false,
        }
    }

    /// Read a single character, returning `END_OF_STREAM` (-1) at EOF.
    /// Mirrors Java `ExtendedBufferedReader.read()`.
    pub(crate) fn read_char(&mut self) -> Result<i32, CsvError> {
        let current = if let Some(peeked) = self.peeked.take() {
            peeked
        } else {
            self.read_raw_char()?
        };

        if current == CR as i32 || (current == LF as i32 && self.last_char != CR as i32) {
            self.eol_counter += 1;
        }
        self.last_char = current;
        self.position += 1;
        Ok(current)
    }

    /// Returns the next character without consuming it.
    /// Does NOT affect `last_char`, `eol_counter`, or `position`.
    /// Mirrors Java `lookAhead()` which uses `mark(1)` / `reset()`.
    pub(crate) fn look_ahead(&mut self) -> Result<i32, CsvError> {
        if let Some(peeked) = self.peeked {
            return Ok(peeked);
        }
        let c = self.read_raw_char()?;
        self.peeked = Some(c);
        Ok(c)
    }

    /// Reads a line (excluding the line terminator).
    /// Sets `last_char` to `LF` on success or `END_OF_STREAM` at EOF.
    /// Increments `eol_counter` on success.
    /// Mirrors Java `readLine()`.
    pub(crate) fn read_line(&mut self) -> Result<Option<String>, CsvError> {
        // If there's a peeked char, prepend it before reading line via BufRead
        let mut line = String::new();

        // Handle peeked character first
        if let Some(peeked) = self.peeked.take() {
            if peeked == END_OF_STREAM {
                // EOF was peeked
                self.last_char = END_OF_STREAM;
                return Ok(None);
            }
            // peeked is a valid char; put it at the start of line if not EOL,
            // or treat it as an empty line if it's CR/LF
            let ch = char::from_u32(peeked as u32).unwrap_or('\0');
            if ch == '\n' {
                // peeked newline: return empty line
                self.last_char = LF as i32;
                self.eol_counter += 1;
                return Ok(Some(String::new()));
            } else if ch == '\r' {
                // peeked CR: consume optional following LF
                let next = self.read_raw_char()?;
                if next != LF as i32 {
                    // put it back
                    self.peeked = Some(next);
                }
                self.last_char = LF as i32;
                self.eol_counter += 1;
                return Ok(Some(String::new()));
            } else {
                line.push(ch);
            }
        }

        // Read rest of line using BufRead::read_line
        let mut buf = String::new();
        let n = self.reader.read_line(&mut buf).map_err(CsvError::Io)?;

        if n == 0 && line.is_empty() {
            // true EOF
            self.last_char = END_OF_STREAM;
            return Ok(None);
        }

        // Strip trailing line terminator from buf and append to line
        if buf.ends_with('\n') {
            buf.pop();
            if buf.ends_with('\r') {
                buf.pop();
            }
        } else if buf.ends_with('\r') {
            buf.pop();
        }
        line.push_str(&buf);

        self.last_char = LF as i32;
        self.eol_counter += 1;
        Ok(Some(line))
    }

    /// Returns the last character returned by `read_char()`.
    /// `UNDEFINED` before first read, `END_OF_STREAM` at EOF.
    pub(crate) fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number (1-based while inside a line, 0 at start).
    /// Mirrors Java `getCurrentLineNumber()`.
    pub(crate) fn get_current_line_number(&self) -> u64 {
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

    /// Returns the number of characters consumed by `read_char()`.
    /// Mirrors Java `getPosition()`.
    pub(crate) fn get_position(&self) -> u64 {
        self.position
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed
    }

    pub(crate) fn close(&mut self) {
        self.closed = true;
        self.last_char = END_OF_STREAM;
    }

    /// Read one UTF-8 scalar from the underlying BufReader.
    /// Returns `END_OF_STREAM` at EOF.
    fn read_raw_char(&mut self) -> Result<i32, CsvError> {
        let mut buf = [0u8; 1];
        match self.reader.read(&mut buf) {
            Ok(0) => Ok(END_OF_STREAM),
            Ok(_) => {
                let b = buf[0];
                // Fast path: ASCII
                if b < 0x80 {
                    return Ok(b as i32);
                }
                // Multi-byte UTF-8: determine sequence length
                let (extra, mut cp) = if b & 0xE0 == 0xC0 {
                    (1usize, (b & 0x1F) as u32)
                } else if b & 0xF0 == 0xE0 {
                    (2usize, (b & 0x0F) as u32)
                } else if b & 0xF8 == 0xF0 {
                    (3usize, (b & 0x07) as u32)
                } else {
                    return Err(CsvError::ParseError(format!(
                        "Invalid UTF-8 leading byte: 0x{:02X}",
                        b
                    )));
                };
                for _ in 0..extra {
                    let mut cb = [0u8; 1];
                    self.reader
                        .read_exact(&mut cb)
                        .map_err(CsvError::Io)?;
                    cp = (cp << 6) | ((cb[0] & 0x3F) as u32);
                }
                Ok(cp as i32)
            }
            Err(e) => Err(CsvError::Io(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make(s: &str) -> ExtendedBufferedReader<Cursor<Vec<u8>>> {
        ExtendedBufferedReader::new(Cursor::new(s.as_bytes().to_vec()))
    }

    // ── initial state ─────────────────────────────────────────────────────────

    #[test]
    fn initial_last_char_is_undefined() {
        let r = make("x");
        assert_eq!(r.get_last_char(), UNDEFINED);
    }

    #[test]
    fn initial_position_is_zero() {
        let r = make("x");
        assert_eq!(r.get_position(), 0);
    }

    #[test]
    fn initial_line_number_is_zero() {
        let r = make("x");
        // UNDEFINED → eol_counter branch → 0
        assert_eq!(r.get_current_line_number(), 0);
    }

    // ── read_char ──────────────────────────────────────────────────────────────

    #[test]
    fn read_single_char() {
        let mut r = make("A");
        assert_eq!(r.read_char().unwrap(), 'A' as i32);
        assert_eq!(r.get_last_char(), 'A' as i32);
        assert_eq!(r.get_position(), 1);
    }

    #[test]
    fn read_char_eof_returns_end_of_stream() {
        let mut r = make("");
        assert_eq!(r.read_char().unwrap(), END_OF_STREAM);
        assert_eq!(r.get_last_char(), END_OF_STREAM);
    }

    #[test]
    fn read_char_increments_position() {
        let mut r = make("abc");
        r.read_char().unwrap();
        r.read_char().unwrap();
        assert_eq!(r.get_position(), 2);
    }

    // ── look_ahead ────────────────────────────────────────────────────────────

    #[test]
    fn look_ahead_does_not_consume() {
        let mut r = make("AB");
        assert_eq!(r.look_ahead().unwrap(), 'A' as i32);
        assert_eq!(r.get_last_char(), UNDEFINED); // unchanged
        assert_eq!(r.get_position(), 0); // unchanged
        // read_char still returns A
        assert_eq!(r.read_char().unwrap(), 'A' as i32);
    }

    #[test]
    fn look_ahead_twice_returns_same() {
        let mut r = make("X");
        let a = r.look_ahead().unwrap();
        let b = r.look_ahead().unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn look_ahead_at_eof() {
        let mut r = make("");
        assert_eq!(r.look_ahead().unwrap(), END_OF_STREAM);
    }

    #[test]
    fn look_ahead_after_last_char() {
        let mut r = make("A");
        r.read_char().unwrap();
        assert_eq!(r.look_ahead().unwrap(), END_OF_STREAM);
    }

    // ── EOL counting ─────────────────────────────────────────────────────────

    #[test]
    fn lf_increments_eol() {
        let mut r = make("a\nb");
        r.read_char().unwrap(); // 'a'
        r.read_char().unwrap(); // '\n'
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn cr_increments_eol() {
        let mut r = make("a\rb");
        r.read_char().unwrap(); // 'a'
        r.read_char().unwrap(); // '\r'
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn crlf_increments_eol_once() {
        let mut r = make("a\r\nb");
        r.read_char().unwrap(); // 'a'
        r.read_char().unwrap(); // '\r' → eol=1
        r.read_char().unwrap(); // '\n', lastChar==CR → NOT counted
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn multiple_lf_lines() {
        let mut r = make("a\nb\nc");
        for _ in 0..5 {
            r.read_char().unwrap();
        }
        assert_eq!(r.eol_counter, 2);
    }

    // ── get_current_line_number ───────────────────────────────────────────────

    #[test]
    fn line_number_mid_line() {
        let mut r = make("ab\ncd");
        r.read_char().unwrap(); // 'a', eol=0, not at EOL → line 1
        assert_eq!(r.get_current_line_number(), 1);
    }

    #[test]
    fn line_number_at_lf() {
        let mut r = make("a\n");
        r.read_char().unwrap(); // 'a'
        r.read_char().unwrap(); // '\n', eol=1
        assert_eq!(r.get_current_line_number(), 1); // at EOL → eol_counter
    }

    #[test]
    fn line_number_after_lf() {
        let mut r = make("a\nb");
        r.read_char().unwrap(); // 'a'
        r.read_char().unwrap(); // '\n'
        r.read_char().unwrap(); // 'b', eol=1, not at EOL → line 2
        assert_eq!(r.get_current_line_number(), 2);
    }

    // ── read_line ─────────────────────────────────────────────────────────────

    #[test]
    fn read_line_simple() {
        let mut r = make("hello\nworld");
        let line = r.read_line().unwrap();
        assert_eq!(line.as_deref(), Some("hello"));
        assert_eq!(r.get_last_char(), LF as i32);
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn read_line_eof_returns_none() {
        let mut r = make("");
        assert_eq!(r.read_line().unwrap(), None);
        assert_eq!(r.get_last_char(), END_OF_STREAM);
    }

    #[test]
    fn read_line_strips_crlf() {
        let mut r = make("line1\r\nline2");
        let line = r.read_line().unwrap();
        assert_eq!(line.as_deref(), Some("line1"));
    }

    #[test]
    fn read_line_sets_last_char_to_lf() {
        let mut r = make("abc\ndef");
        r.read_line().unwrap();
        assert_eq!(r.get_last_char(), LF as i32);
    }

    #[test]
    fn read_line_no_newline_at_end() {
        let mut r = make("only");
        let line = r.read_line().unwrap();
        assert_eq!(line.as_deref(), Some("only"));
    }

    // ── EOF sentinel ──────────────────────────────────────────────────────────

    #[test]
    fn eof_sentinel_is_minus_one() {
        assert_eq!(END_OF_STREAM, -1);
        let mut r = make("");
        assert_eq!(r.read_char().unwrap(), -1);
    }

    #[test]
    fn close_sets_last_char_to_eof() {
        let mut r = make("hello");
        r.close();
        assert!(r.is_closed());
        assert_eq!(r.get_last_char(), END_OF_STREAM);
    }

    // ── interleaved look_ahead + read_char with EOL ───────────────────────────

    #[test]
    fn look_ahead_before_newline_does_not_double_count() {
        let mut r = make("a\nb");
        r.read_char().unwrap(); // 'a'
        let peeked = r.look_ahead().unwrap(); // peek '\n'
        assert_eq!(peeked, '\n' as i32);
        r.read_char().unwrap(); // actually consume '\n' → eol=1
        assert_eq!(r.eol_counter, 1);
        r.read_char().unwrap(); // 'b'
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn look_ahead_crlf_eol_counts_once() {
        let mut r = make("\r\n");
        let peeked = r.look_ahead().unwrap(); // peek '\r'
        assert_eq!(peeked, '\r' as i32);
        r.read_char().unwrap(); // '\r' → eol=1
        r.read_char().unwrap(); // '\n', lastChar==CR → NOT counted
        assert_eq!(r.eol_counter, 1);
    }
}
