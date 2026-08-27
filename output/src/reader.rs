use std::collections::VecDeque;
use std::io::{BufReader, Read};
use crate::constants::{UNDEFINED, CR, LF};
use crate::error::CsvError;

/// EOF sentinel (matches Java's IOUtils.EOF = -1).
pub const EOF: i32 = -1;

/// A buffered reader over a UTF-8 byte stream that:
/// - Decodes characters one at a time
/// - Tracks character position (not bytes)
/// - Tracks line numbers (1-based after first newline)
/// - Supports single-char and multi-char lookahead (peek)
/// - Exposes lastChar (the last consumed character)
///
/// Analog of Java's ExtendedBufferedReader.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    /// Lookahead buffer — chars decoded but not yet consumed.
    peeked: VecDeque<char>,
    /// Last character returned by read_char() as i32.
    /// Starts as UNDEFINED (-2); EOF (-1) once stream is exhausted.
    last_char: i32,
    /// Number of EOL sequences seen so far.
    line_number: u64,
    /// Number of characters consumed (position; does NOT advance on EOF).
    position: u64,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Creates a new ExtendedBufferedReader wrapping the given reader.
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            peeked: VecDeque::new(),
            last_char: UNDEFINED,
            line_number: 0,
            position: 0,
        }
    }

    // ------------------------------------------------------------------
    // Internal UTF-8 decoding
    // ------------------------------------------------------------------

    /// Reads one UTF-8 character from the inner stream.
    /// Returns `None` on EOF, or an error on invalid data.
    fn decode_one(&mut self) -> Result<Option<char>, CsvError> {
        let mut buf = [0u8; 1];
        match self.inner.read(&mut buf[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => {}
            Err(e) => return Err(CsvError::Io(e)),
        }
        let b0 = buf[0];
        if b0 < 0x80 {
            return Ok(Some(b0 as char));
        }
        // Multi-byte UTF-8
        let (extra, min_cp) = if b0 < 0xE0 {
            (1usize, 0x80u32)
        } else if b0 < 0xF0 {
            (2usize, 0x800u32)
        } else {
            (3usize, 0x10000u32)
        };
        let mut bytes = [b0, 0, 0, 0];
        let n = self.inner.read(&mut bytes[1..=extra]).map_err(CsvError::Io)?;
        if n < extra {
            return Err(CsvError::Parse("Truncated UTF-8 sequence".to_string()));
        }
        let s = std::str::from_utf8(&bytes[..=extra])
            .map_err(|_| CsvError::Parse("Invalid UTF-8".to_string()))?;
        let ch = s.chars().next().unwrap();
        let cp = ch as u32;
        if cp < min_cp {
            return Err(CsvError::Parse("Overlong UTF-8 encoding".to_string()));
        }
        Ok(Some(ch))
    }

    /// Ensures the peeked buffer has at least `n` characters (or fewer if EOF).
    fn fill_peek(&mut self, n: usize) -> Result<(), CsvError> {
        while self.peeked.len() < n {
            match self.decode_one()? {
                Some(ch) => self.peeked.push_back(ch),
                None => break,
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // Public API
    // ------------------------------------------------------------------

    /// Reads the next character and returns it as an i32.
    /// Returns EOF (-1) at end of stream.
    /// Advances position (except on EOF).
    /// Updates line_number and last_char.
    pub fn read_char(&mut self) -> Result<i32, CsvError> {
        self.fill_peek(1)?;
        let ch_opt = self.peeked.pop_front();
        let current: i32 = match ch_opt {
            None => EOF,
            Some(ch) => ch as i32,
        };

        // Line number tracking (mirrors Java logic):
        // increment on CR, on LF (unless preceded by CR), on EOF (unless preceded by CR/LF/EOF)
        let lc = self.last_char;
        if current == CR as i32
            || (current == LF as i32 && lc != CR as i32)
            || (current == EOF && lc != CR as i32 && lc != LF as i32 && lc != EOF)
        {
            self.line_number += 1;
        }

        self.last_char = current;
        // Position advances only on non-EOF
        if current != EOF {
            self.position += 1;
        }
        Ok(current)
    }

    /// Peeks at the next character without consuming it.
    /// Returns EOF (-1) if at end of stream.
    pub fn peek(&mut self) -> Result<i32, CsvError> {
        self.fill_peek(1)?;
        Ok(match self.peeked.front() {
            None => EOF,
            Some(&ch) => ch as i32,
        })
    }

    /// Fills `buf` with the next `buf.len()` peeked characters (without consuming).
    /// Stops early (leaves remaining slots as '\0') if EOF is reached.
    pub fn peek_buf(&mut self, buf: &mut [char]) -> Result<(), CsvError> {
        self.fill_peek(buf.len())?;
        for (i, slot) in buf.iter_mut().enumerate() {
            *slot = match self.peeked.get(i) {
                Some(&ch) => ch,
                None => '\0',
            };
        }
        Ok(())
    }

    /// Reads up to `buf.len()` characters into `buf`, consuming them.
    /// Returns the number of characters actually read, or -1 on immediate EOF.
    pub fn read_into(&mut self, buf: &mut [char]) -> Result<i32, CsvError> {
        self.fill_peek(buf.len())?;
        if self.peeked.is_empty() {
            // Update last_char/position on EOF
            self.last_char = EOF;
            return Ok(EOF);
        }
        let mut count = 0usize;
        for slot in buf.iter_mut() {
            match self.peeked.pop_front() {
                Some(ch) => {
                    *slot = ch;
                    count += 1;
                }
                None => break,
            }
        }
        if count > 0 {
            self.last_char = buf[count - 1] as i32;
            self.position += count as u64;
        }
        Ok(count as i32)
    }

    /// Returns the last character consumed (UNDEFINED if nothing read yet, EOF at end).
    pub fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number.
    /// If the last char was a line terminator, UNDEFINED, or EOF, return the raw count.
    /// Otherwise add 1 to account for being in the middle of a line.
    pub fn get_line_number(&self) -> u64 {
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

    /// Returns the character position (number of chars consumed so far).
    pub fn get_position(&self) -> u64 {
        self.position
    }

    /// Reads a line (consuming through EOL), returning the content without EOL chars.
    /// Returns `None` on immediate EOF.
    /// Handles CR, LF, CRLF, and Unicode line separators (U+2028, U+0085, U+2029).
    pub fn read_line(&mut self) -> Result<Option<String>, CsvError> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let mut buf = String::new();
        loop {
            let current = self.read_char()?;
            if current == EOF {
                break;
            }
            let ch_u32 = current as u32;
            if current == CR as i32 {
                // Consume LF if next is LF (CRLF handling)
                if self.peek()? == LF as i32 {
                    self.read_char()?;
                }
                break;
            }
            if current == LF as i32
                || ch_u32 == 0x2028  // LINE_SEPARATOR
                || ch_u32 == 0x0085  // NEXT_LINE
                || ch_u32 == 0x2029  // PARAGRAPH_SEPARATOR
            {
                break;
            }
            // Use the actual char (not truncated to u8)
            let real_char = char::from_u32(current as u32).unwrap_or('\u{FFFD}');
            buf.push(real_char);
        }
        Ok(Some(buf))
    }

    /// Returns true if the underlying reader is exhausted (EOF was the last char read).
    pub fn is_closed(&self) -> bool {
        self.last_char == EOF
    }
}

// -------------------------------------------------------------------------
// Unit tests
// -------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::UNDEFINED;

    fn make_reader(s: &str) -> ExtendedBufferedReader<&[u8]> {
        ExtendedBufferedReader::new(s.as_bytes())
    }

    #[test]
    fn test_initial_state() {
        let r = make_reader("abc");
        assert_eq!(r.get_last_char(), UNDEFINED);
        assert_eq!(r.get_position(), 0);
        assert_eq!(r.get_line_number(), 0);
    }

    #[test]
    fn test_read_simple() {
        let mut r = make_reader("ab");
        assert_eq!(r.read_char().unwrap(), 'a' as i32);
        assert_eq!(r.get_last_char(), 'a' as i32);
        assert_eq!(r.get_position(), 1);
        assert_eq!(r.read_char().unwrap(), 'b' as i32);
        assert_eq!(r.read_char().unwrap(), EOF);
        assert_eq!(r.get_position(), 2); // EOF does not advance
    }

    #[test]
    fn test_peek_does_not_advance() {
        let mut r = make_reader("ab");
        assert_eq!(r.peek().unwrap(), 'a' as i32);
        assert_eq!(r.get_position(), 0);
        assert_eq!(r.read_char().unwrap(), 'a' as i32);
        assert_eq!(r.get_position(), 1);
    }

    #[test]
    fn test_line_number_lf() {
        let mut r = make_reader("a\nb");
        r.read_char().unwrap(); // 'a'
        assert_eq!(r.get_line_number(), 1); // in middle of line 1
        r.read_char().unwrap(); // '\n' -> line_number becomes 1
        assert_eq!(r.get_line_number(), 1); // at EOL
        r.read_char().unwrap(); // 'b'
        assert_eq!(r.get_line_number(), 2); // in middle of line 2
    }

    #[test]
    fn test_line_number_crlf() {
        let mut r = make_reader("a\r\nb");
        r.read_char().unwrap(); // 'a'
        r.read_char().unwrap(); // '\r' -> line_number becomes 1
        r.read_char().unwrap(); // '\n' -> last was CR so no increment
        assert_eq!(r.get_line_number(), 1);
        r.read_char().unwrap(); // 'b'
        assert_eq!(r.get_line_number(), 2);
    }

    #[test]
    fn test_line_number_cr_only() {
        let mut r = make_reader("a\rb");
        r.read_char().unwrap(); // 'a'
        r.read_char().unwrap(); // '\r' -> line_number becomes 1
        assert_eq!(r.get_line_number(), 1);
        r.read_char().unwrap(); // 'b'
        assert_eq!(r.get_line_number(), 2);
    }

    #[test]
    fn test_peek_buf() {
        let mut r = make_reader("hello");
        let mut buf = ['\0'; 3];
        r.peek_buf(&mut buf).unwrap();
        assert_eq!(&buf, &['h', 'e', 'l']);
        // Still not consumed
        assert_eq!(r.get_position(), 0);
        assert_eq!(r.read_char().unwrap(), 'h' as i32);
    }

    #[test]
    fn test_read_into() {
        let mut r = make_reader("abc");
        let mut buf = ['\0'; 3];
        let n = r.read_into(&mut buf).unwrap();
        assert_eq!(n, 3);
        assert_eq!(&buf, &['a', 'b', 'c']);
        assert_eq!(r.get_last_char(), 'c' as i32);
    }

    #[test]
    fn test_read_line() {
        let mut r = make_reader("hello\nworld\n");
        let line1 = r.read_line().unwrap().unwrap();
        assert_eq!(line1, "hello");
        let line2 = r.read_line().unwrap().unwrap();
        assert_eq!(line2, "world");
        let line3 = r.read_line().unwrap();
        assert!(line3.is_none());
    }

    #[test]
    fn test_read_line_crlf() {
        let mut r = make_reader("a\r\nb");
        let line = r.read_line().unwrap().unwrap();
        assert_eq!(line, "a");
        let line2 = r.read_line().unwrap().unwrap();
        assert_eq!(line2, "b");
    }

    #[test]
    fn test_utf8_multibyte() {
        let s = "α,β";
        let mut r = make_reader(s);
        let c1 = r.read_char().unwrap();
        assert_eq!(char::from_u32(c1 as u32).unwrap(), 'α');
        let c2 = r.read_char().unwrap();
        assert_eq!(char::from_u32(c2 as u32).unwrap(), ',');
        let c3 = r.read_char().unwrap();
        assert_eq!(char::from_u32(c3 as u32).unwrap(), 'β');
    }

    #[test]
    fn test_empty_input() {
        let mut r = make_reader("");
        assert_eq!(r.peek().unwrap(), EOF);
        assert_eq!(r.read_char().unwrap(), EOF);
    }

    #[test]
    fn test_read_line_eof_no_newline() {
        let mut r = make_reader("hello");
        let line = r.read_line().unwrap().unwrap();
        assert_eq!(line, "hello");
        let line2 = r.read_line().unwrap();
        assert!(line2.is_none());
    }
}
