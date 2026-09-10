//! Port of ExtendedBufferedReader.java from Apache Commons CSV.

use std::io::{self, BufRead, BufReader, Read};

use crate::constants::{CR, END_OF_STREAM, LF, UNDEFINED};

/// A buffered character reader with look-ahead support, EOL counting, and
/// position tracking — mirrors `ExtendedBufferedReader` from Commons CSV.
///
/// Operates over UTF-16 code units (i32 values 0–65535), matching Java's
/// `char` semantics. Non-BMP characters produce two surrogate code units.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    /// Pending surrogate code unit for non-BMP characters (high surrogate
    /// already returned; this holds the low surrogate to return next).
    pending_surrogate: Option<i32>,
    /// Last char returned by `read()` or set by `read_line()`/`close()`.
    last_char: i32,
    /// Count of EOL sequences (CR, LF not preceded by CR, CRLF counts once).
    eol_counter: i64,
    /// Number of characters consumed by `read()`.
    position: i64,
    closed: bool,
}

impl<R: Read> ExtendedBufferedReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            inner: BufReader::new(reader),
            pending_surrogate: None,
            last_char: UNDEFINED,
            eol_counter: 0,
            position: 0,
            closed: false,
        }
    }

    /// Read the next character as a UTF-16 code unit, returning
    /// `END_OF_STREAM` (-1) at EOF.  Counts EOL sequences and tracks position.
    pub fn read(&mut self) -> io::Result<i32> {
        let current = self.read_raw()?;
        if current == CR as i32 || (current == LF as i32 && self.last_char != CR as i32) {
            self.eol_counter += 1;
        }
        self.last_char = current;
        self.position += 1;
        Ok(self.last_char)
    }

    /// Returns the last character that was read (not affected by `look_ahead`).
    pub fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Peek at the next character without advancing state.
    pub fn look_ahead(&mut self) -> io::Result<i32> {
        // If there's a pending surrogate, that's the next code unit.
        if let Some(s) = self.pending_surrogate {
            return Ok(s);
        }
        let buf = self.inner.fill_buf()?;
        if buf.is_empty() {
            return Ok(END_OF_STREAM);
        }
        // Decode first code unit only (don't advance position).
        Ok(peek_first_code_unit(buf))
    }

    /// Read a line (dropping terminators). Returns `None` at EOF.
    /// Handles CR, LF, and CRLF terminators matching Java's BufferedReader.readLine().
    /// Sets `last_char` to LF when a line is returned, or EOF at end-of-stream.
    /// Increments `eol_counter` when a line is returned.
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        let mut line = String::new();
        // Read char by char so we can detect CR-only terminators.
        loop {
            let buf = self.inner.fill_buf()?;
            if buf.is_empty() {
                // EOF
                if line.is_empty() {
                    self.last_char = END_OF_STREAM;
                    return Ok(None);
                }
                // Non-empty line with no terminator at EOF (like Java readLine)
                self.last_char = LF as i32;
                self.eol_counter += 1;
                return Ok(Some(line));
            }
            let c = decode_next_char(buf);
            let len = c.len_utf8();
            self.inner.consume(len);

            match c {
                '\n' => {
                    // LF terminates the line
                    self.last_char = LF as i32;
                    self.eol_counter += 1;
                    return Ok(Some(line));
                }
                '\r' => {
                    // CR terminates the line; consume optional following LF
                    let buf2 = self.inner.fill_buf()?;
                    if !buf2.is_empty() && buf2[0] == b'\n' {
                        self.inner.consume(1);
                    }
                    self.last_char = LF as i32;
                    self.eol_counter += 1;
                    return Ok(Some(line));
                }
                other => {
                    line.push(other);
                }
            }
        }
    }

    /// Returns the current line number (1-based counting of completed lines).
    /// When positioned at an EOL, EOF, start, or UNDEFINED the counter is exact;
    /// otherwise returns `eol_counter + 1` (we're inside the next line).
    pub fn get_current_line_number(&self) -> i64 {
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

    /// Total number of characters consumed by `read()`.
    pub fn get_position(&self) -> i64 {
        self.position
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn close(&mut self) {
        self.closed = true;
        self.last_char = END_OF_STREAM;
    }

    // ── helpers ──────────────────────────────────────────────────────────────

    /// Read one UTF-16 code unit from `inner`, returning `END_OF_STREAM` at EOF.
    /// For BMP characters returns the scalar value directly.
    /// For non-BMP (supplementary) characters the high surrogate is returned
    /// now and the low surrogate is stored in `pending_surrogate` for the next call.
    fn read_raw(&mut self) -> io::Result<i32> {
        // Drain pending low surrogate first.
        if let Some(s) = self.pending_surrogate.take() {
            return Ok(s);
        }
        let buf = self.inner.fill_buf()?;
        if buf.is_empty() {
            return Ok(END_OF_STREAM);
        }
        let c = decode_next_char(buf);
        let len = c.len_utf8();
        self.inner.consume(len);

        let cp = c as u32;
        if cp <= 0xFFFF {
            // BMP: one code unit
            Ok(cp as i32)
        } else {
            // Supplementary: encode as surrogate pair
            let cp = cp - 0x10000;
            let high = 0xD800 + (cp >> 10);
            let low = 0xDC00 + (cp & 0x3FF);
            self.pending_surrogate = Some(low as i32);
            Ok(high as i32)
        }
    }
}

/// Decode the first UTF-8 char from bytes. Assumes non-empty buf.
fn decode_next_char(buf: &[u8]) -> char {
    if buf[0] < 0x80 {
        return buf[0] as char;
    }
    let width = if buf[0] & 0xF0 == 0xF0 {
        4
    } else if buf[0] & 0xE0 == 0xE0 {
        3
    } else {
        2
    };
    let len = width.min(buf.len());
    if let Ok(s) = std::str::from_utf8(&buf[..len]) {
        s.chars().next().unwrap_or(buf[0] as char)
    } else {
        buf[0] as char
    }
}

/// Peek at the first UTF-16 code unit without consuming. Returns high surrogate
/// for non-BMP characters (the caller only needs to know what's next for look_ahead).
fn peek_first_code_unit(buf: &[u8]) -> i32 {
    let c = decode_next_char(buf);
    let cp = c as u32;
    if cp <= 0xFFFF {
        cp as i32
    } else {
        // Return high surrogate
        let cp = cp - 0x10000;
        (0xD800 + (cp >> 10)) as i32
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{CR, END_OF_STREAM, LF, UNDEFINED};

    fn reader(s: &str) -> ExtendedBufferedReader<&[u8]> {
        ExtendedBufferedReader::new(s.as_bytes())
    }

    // ── initial state ──────────────────────────────────────────────────────

    #[test]
    fn initial_state() {
        let r = reader("hello");
        assert_eq!(r.get_last_char(), UNDEFINED);
        assert_eq!(r.get_position(), 0);
        assert_eq!(r.get_current_line_number(), 0);
        assert!(!r.is_closed());
    }

    // ── read / position ────────────────────────────────────────────────────

    #[test]
    fn read_advances_position() {
        let mut r = reader("ab");
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.get_position(), 1);
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.get_position(), 2);
        assert_eq!(r.read().unwrap(), END_OF_STREAM);
    }

    #[test]
    fn read_eof_sets_last_char_and_increments_position() {
        let mut r = reader("");
        let c = r.read().unwrap();
        assert_eq!(c, END_OF_STREAM);
        assert_eq!(r.get_last_char(), END_OF_STREAM);
        assert_eq!(r.get_position(), 1);
    }

    // ── EOL counting ───────────────────────────────────────────────────────

    #[test]
    fn lf_counts_once() {
        let mut r = reader("a\nb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\n'
        assert_eq!(r.eol_counter, 1);
        r.read().unwrap(); // 'b'
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn cr_counts_once() {
        let mut r = reader("a\rb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\r'
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn crlf_counts_once() {
        let mut r = reader("a\r\nb");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\r' -> eol=1
        r.read().unwrap(); // '\n' -> last_char==CR so NOT counted again
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn multiple_newlines() {
        let mut r = reader("\n\r\n\r");
        r.read().unwrap(); // '\n' eol=1
        r.read().unwrap(); // '\r' eol=2
        r.read().unwrap(); // '\n' last==CR, skip -> eol=2
        r.read().unwrap(); // '\r' eol=3
        assert_eq!(r.eol_counter, 3);
    }

    // ── look_ahead ─────────────────────────────────────────────────────────

    #[test]
    fn look_ahead_does_not_change_state() {
        let mut r = reader("ab");
        r.read().unwrap(); // 'a'
        let la = r.look_ahead().unwrap();
        assert_eq!(la, 'b' as i32);
        assert_eq!(r.get_last_char(), 'a' as i32);
        assert_eq!(r.get_position(), 1);
        assert_eq!(r.eol_counter, 0);
        // next read still returns 'b'
        assert_eq!(r.read().unwrap(), 'b' as i32);
    }

    #[test]
    fn look_ahead_at_eof() {
        let mut r = reader("");
        assert_eq!(r.look_ahead().unwrap(), END_OF_STREAM);
    }

    // ── read_line ──────────────────────────────────────────────────────────

    #[test]
    fn read_line_basic() {
        let mut r = reader("hello\nworld");
        let line = r.read_line().unwrap();
        assert_eq!(line.as_deref(), Some("hello"));
        assert_eq!(r.get_last_char(), LF as i32);
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn read_line_crlf() {
        let mut r = reader("hello\r\nworld");
        let line = r.read_line().unwrap();
        assert_eq!(line.as_deref(), Some("hello"));
        assert_eq!(r.get_last_char(), LF as i32);
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn read_line_cr_only() {
        let mut r = reader("hello\rworld");
        let line = r.read_line().unwrap();
        // Bare CR should terminate the line (Java BufferedReader.readLine() behavior)
        assert_eq!(line.as_deref(), Some("hello"));
        assert_eq!(r.get_last_char(), LF as i32);
        assert_eq!(r.eol_counter, 1);
        // next line should be "world"
        let line2 = r.read_line().unwrap();
        assert_eq!(line2.as_deref(), Some("world"));
    }

    #[test]
    fn read_line_eof() {
        let mut r = reader("");
        let line = r.read_line().unwrap();
        assert!(line.is_none());
        assert_eq!(r.get_last_char(), END_OF_STREAM);
    }

    #[test]
    fn read_line_no_terminator() {
        // Line at EOF without terminator should still be returned
        let mut r = reader("hello");
        let line = r.read_line().unwrap();
        assert_eq!(line.as_deref(), Some("hello"));
        assert_eq!(r.get_last_char(), LF as i32);
        assert_eq!(r.eol_counter, 1);
    }

    // ── get_current_line_number ────────────────────────────────────────────

    #[test]
    fn line_number_at_start() {
        let r = reader("abc");
        assert_eq!(r.get_current_line_number(), 0);
    }

    #[test]
    fn line_number_mid_line() {
        let mut r = reader("abc\ndef");
        r.read().unwrap(); // 'a'
        assert_eq!(r.get_current_line_number(), 1); // inside line 1
    }

    #[test]
    fn line_number_at_lf() {
        let mut r = reader("abc\n");
        for _ in 0..4 {
            r.read().unwrap();
        }
        // last_char == LF, eol_counter == 1 -> returns 1
        assert_eq!(r.get_current_line_number(), 1);
    }

    #[test]
    fn line_number_after_eof() {
        let mut r = reader("a\n");
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // '\n'
        r.read().unwrap(); // EOF -> last_char=EOF
        assert_eq!(r.get_current_line_number(), 1);
    }

    // ── UTF-16 surrogate pair ──────────────────────────────────────────────

    #[test]
    fn non_bmp_char_produces_surrogates() {
        // U+1F600 GRINNING FACE: should produce high surrogate 0xD83D then low 0xDE00
        let emoji = "\u{1F600}";
        let mut r = reader(emoji);
        let high = r.read().unwrap();
        let low = r.read().unwrap();
        assert!(high >= 0xD800 && high <= 0xDBFF, "expected high surrogate, got 0x{:X}", high);
        assert!(low >= 0xDC00 && low <= 0xDFFF, "expected low surrogate, got 0x{:X}", low);
    }

    // ── close ──────────────────────────────────────────────────────────────

    #[test]
    fn close_sets_flags() {
        let mut r = reader("hello");
        r.close();
        assert!(r.is_closed());
        assert_eq!(r.get_last_char(), END_OF_STREAM);
    }
}
