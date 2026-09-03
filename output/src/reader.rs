// Port of ExtendedBufferedReader.java
use crate::constants::{CR, END_OF_STREAM, LF, UNDEFINED};
use std::io::{self, BufRead, BufReader, Read};

/// A special buffered reader which supports sophisticated read access.
/// Tracks position, last char, and EOL counts.
pub struct ExtendedBufferedReader {
    inner: BufReader<Box<dyn Read>>,
    /// The last char returned (as i32: -1=EOS, -2=UNDEFINED, else char value)
    last_char: i32,
    /// Count of EOLs (CR / LF not preceded by CR / CRLF counts once)
    eol_counter: i64,
    /// Number of characters read so far (NOT updated by read_line)
    position: i64,
    closed: bool,
}

impl ExtendedBufferedReader {
    pub fn new<R: Read + 'static>(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(Box::new(reader)),
            last_char: UNDEFINED,
            eol_counter: 0,
            position: 0,
            closed: false,
        }
    }

    /// Read the next character. Returns END_OF_STREAM (-1) at EOF.
    /// Updates last_char, position, eol_counter.
    pub fn read(&mut self) -> Result<i32, io::Error> {
        let current = self.read_char()?;
        if current == CR as i32 || (current == LF as i32 && self.last_char != CR as i32) {
            self.eol_counter += 1;
        }
        self.last_char = current;
        self.position += 1;
        Ok(self.last_char)
    }

    fn read_char(&mut self) -> Result<i32, io::Error> {
        let mut byte = [0u8; 1];
        match self.inner.read(&mut byte) {
            Ok(0) => Ok(END_OF_STREAM),
            Ok(_) => {
                let b0 = byte[0];
                if b0 < 0x80 {
                    Ok(b0 as i32)
                } else {
                    // Multi-byte UTF-8
                    let extra = if b0 & 0xF0 == 0xF0 {
                        3
                    } else if b0 & 0xE0 == 0xE0 {
                        2
                    } else {
                        1
                    };
                    let mut buf = vec![b0];
                    for _ in 0..extra {
                        let mut b = [0u8; 1];
                        match self.inner.read(&mut b) {
                            Ok(0) => break,
                            Ok(_) => buf.push(b[0]),
                            Err(e) => return Err(e),
                        }
                    }
                    match std::str::from_utf8(&buf) {
                        Ok(s) => Ok(s.chars().next().unwrap() as i32),
                        Err(_) => Ok(b0 as i32),
                    }
                }
            }
            Err(e) => Err(e),
        }
    }

    /// Returns the last character that was read (not affected by look_ahead).
    pub fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Look ahead one character without consuming it or affecting lastChar/position/eol_counter.
    pub fn look_ahead(&mut self) -> Result<i32, io::Error> {
        let buf = self.inner.fill_buf()?;
        if buf.is_empty() {
            return Ok(END_OF_STREAM);
        }
        let b0 = buf[0];
        if b0 < 0x80 {
            return Ok(b0 as i32);
        }
        let extra = if b0 & 0xF0 == 0xF0 { 4 } else if b0 & 0xE0 == 0xE0 { 3 } else { 2 };
        let available = buf.len().min(extra);
        match std::str::from_utf8(&buf[..available]) {
            Ok(s) => Ok(s.chars().next().unwrap() as i32),
            Err(_) => Ok(b0 as i32),
        }
    }

    /// Read a line (for comment processing). Does NOT update position (matches Java
    /// BufferedReader.readLine which bypasses the overridden read() method).
    /// Sets last_char=LF (or END_OF_STREAM at EOF). Increments eol_counter.
    /// Returns None at EOF.
    pub fn read_line(&mut self) -> Result<Option<String>, io::Error> {
        let mut line = String::new();
        let n = self.inner.read_line(&mut line)?;
        if n == 0 {
            self.last_char = END_OF_STREAM;
            return Ok(None);
        }
        // Strip trailing line terminator(s)
        if line.ends_with('\n') {
            line.pop();
            if line.ends_with('\r') {
                line.pop();
            }
        } else if line.ends_with('\r') {
            line.pop();
        }
        self.last_char = LF as i32;
        self.eol_counter += 1;
        // NOTE: position is intentionally NOT updated here, matching Java
        // BufferedReader.readLine which does not go through the overridden read() method.
        Ok(Some(line))
    }

    /// Returns the current line number.
    pub fn get_current_line_number(&self) -> i64 {
        let lc = self.last_char;
        if lc == CR as i32 || lc == LF as i32 || lc == UNDEFINED || lc == END_OF_STREAM {
            self.eol_counter
        } else {
            self.eol_counter + 1
        }
    }

    /// Returns the number of characters read so far (not counting read_line calls).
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read_basic() {
        let mut r = ExtendedBufferedReader::new(std::io::Cursor::new("abc"));
        assert_eq!(r.get_last_char(), UNDEFINED);
        assert_eq!(r.read().unwrap(), 'a' as i32);
        assert_eq!(r.get_position(), 1);
        assert_eq!(r.read().unwrap(), 'b' as i32);
        assert_eq!(r.get_position(), 2);
        assert_eq!(r.read().unwrap(), 'c' as i32);
        assert_eq!(r.get_position(), 3);
        assert_eq!(r.read().unwrap(), END_OF_STREAM);
    }

    #[test]
    fn test_eol_counting() {
        let mut r = ExtendedBufferedReader::new(std::io::Cursor::new("a\r\nb\nc\rd"));
        // 'a'
        r.read().unwrap();
        assert_eq!(r.eol_counter, 0);
        // '\r'
        r.read().unwrap();
        assert_eq!(r.eol_counter, 1);
        // '\n' (preceded by CR - should NOT count)
        r.read().unwrap();
        assert_eq!(r.eol_counter, 1);
        // 'b'
        r.read().unwrap();
        assert_eq!(r.eol_counter, 1);
        // '\n'
        r.read().unwrap();
        assert_eq!(r.eol_counter, 2);
        // 'c'
        r.read().unwrap();
        assert_eq!(r.eol_counter, 2);
        // '\r'
        r.read().unwrap();
        assert_eq!(r.eol_counter, 3);
        // 'd'
        r.read().unwrap();
        assert_eq!(r.eol_counter, 3);
    }

    #[test]
    fn test_look_ahead_no_consume() {
        let mut r = ExtendedBufferedReader::new(std::io::Cursor::new("ab"));
        let la = r.look_ahead().unwrap();
        assert_eq!(la, 'a' as i32);
        assert_eq!(r.get_position(), 0);
        assert_eq!(r.get_last_char(), UNDEFINED);
        // read still returns 'a'
        assert_eq!(r.read().unwrap(), 'a' as i32);
    }

    #[test]
    fn test_read_line_no_position_update() {
        // Key parity fix: read_line must NOT update position
        let mut r = ExtendedBufferedReader::new(std::io::Cursor::new("# comment\ndata"));
        // Read '#'
        r.read().unwrap();
        let pos_before = r.get_position();
        assert_eq!(pos_before, 1);
        let line = r.read_line().unwrap().unwrap();
        assert_eq!(line, " comment");
        // Position must NOT change
        assert_eq!(r.get_position(), pos_before);
        // last_char must be LF
        assert_eq!(r.get_last_char(), LF as i32);
        // eol_counter incremented
        assert_eq!(r.eol_counter, 1);
    }

    #[test]
    fn test_read_line_eof() {
        let mut r = ExtendedBufferedReader::new(std::io::Cursor::new(""));
        let line = r.read_line().unwrap();
        assert!(line.is_none());
        assert_eq!(r.get_last_char(), END_OF_STREAM);
    }

    #[test]
    fn test_current_line_number() {
        let mut r = ExtendedBufferedReader::new(std::io::Cursor::new("a\nb"));
        // At start (UNDEFINED last_char), line = 0
        assert_eq!(r.get_current_line_number(), 0);
        r.read().unwrap(); // 'a'
        assert_eq!(r.get_current_line_number(), 1); // mid-line
        r.read().unwrap(); // '\n'
        assert_eq!(r.get_current_line_number(), 1); // at EOL, eol_counter=1
        r.read().unwrap(); // 'b'
        assert_eq!(r.get_current_line_number(), 2); // mid second line
    }
}
