use crate::error::Result;
use std::collections::VecDeque;
use std::io::{BufReader, Read};

pub const EOF: i32 = -1;

/// Analogue of Java's ExtendedBufferedReader.
/// Provides char-level lookahead, line-number tracking, and last-char access.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    last_char: i32,
    /// Internal line counter (incremented on each EOL seen via read()).
    line_count: u64,
    position: u64,
    /// Lookahead buffer for peeked-but-not-consumed chars.
    lookahead: VecDeque<i32>,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Create a new ExtendedBufferedReader wrapping the given reader.
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: crate::constants::UNDEFINED,
            line_count: 0,
            position: 0,
            lookahead: VecDeque::new(),
        }
    }

    /// Read a single UTF-8 char from the inner reader, returning EOF or char as i32.
    fn read_raw(&mut self) -> Result<i32> {
        let mut buf = [0u8; 4];
        let n = self.inner.read(&mut buf[..1])?;
        if n == 0 {
            return Ok(EOF);
        }
        let b0 = buf[0];
        let char_len = if b0 & 0x80 == 0 {
            1
        } else if b0 & 0xE0 == 0xC0 {
            2
        } else if b0 & 0xF0 == 0xE0 {
            3
        } else {
            4
        };
        if char_len > 1 {
            let n2 = self.inner.read(&mut buf[1..char_len])?;
            if n2 < char_len - 1 {
                return Ok(EOF);
            }
        }
        let s = std::str::from_utf8(&buf[..char_len])
            .map_err(|e| crate::error::CsvError::new(e.to_string()))?;
        Ok(s.chars().next().unwrap() as i32)
    }

    /// Ensure the lookahead buffer has at least `n` chars.
    fn fill_lookahead(&mut self, n: usize) -> Result<()> {
        while self.lookahead.len() < n {
            let ch = self.read_raw()?;
            self.lookahead.push_back(ch);
            if ch == EOF {
                break;
            }
        }
        Ok(())
    }

    /// Update internal state for a consumed char.
    fn consume_char(&mut self, current: i32) {
        let cr = crate::constants::CR as i32;
        let lf = crate::constants::LF as i32;
        // Mirror Java: increment line_count when seeing CR, or LF (not after CR),
        // or EOF (not after CR/LF/EOF).
        if current == cr
            || (current == lf && self.last_char != cr)
            || (current == EOF
                && self.last_char != cr
                && self.last_char != lf
                && self.last_char != EOF)
        {
            self.line_count += 1;
        }
        self.last_char = current;
        self.position += 1;
    }

    /// Read the next character, updating state.
    pub fn read(&mut self) -> Result<i32> {
        let current = if let Some(la) = self.lookahead.pop_front() {
            la
        } else {
            self.read_raw()?
        };
        self.consume_char(current);
        Ok(current)
    }

    /// Peek at the next character without consuming it.
    pub fn peek(&mut self) -> Result<i32> {
        self.fill_lookahead(1)?;
        Ok(*self.lookahead.front().unwrap_or(&EOF))
    }

    /// Peek multiple characters into buf (does NOT consume them).
    /// buf.len() chars are peeked; if fewer are available, remaining entries
    /// stay as '\0'.
    pub fn peek_chars(&mut self, buf: &mut [char]) -> Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        self.fill_lookahead(buf.len())?;
        for (i, b) in buf.iter_mut().enumerate() {
            match self.lookahead.get(i) {
                Some(&ch) if ch != EOF => {
                    *b = char::from_u32(ch as u32).unwrap_or('\0');
                }
                _ => {
                    *b = '\0';
                }
            }
        }
        Ok(())
    }

    /// Read n characters into buf, consuming them. Returns count actually read.
    pub fn read_chars(&mut self, buf: &mut [char]) -> Result<usize> {
        let mut count = 0;
        for b in buf.iter_mut() {
            let ch = self.read()?;
            if ch == EOF {
                break;
            }
            *b = char::from_u32(ch as u32).unwrap_or('\0');
            count += 1;
        }
        Ok(count)
    }

    /// Return the last character read.
    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Return the current line number.
    /// Mirrors Java's getLineNumber(): if last_char is an EOL sentinel, return
    /// the raw counter; otherwise return counter + 1.
    pub fn line_number(&self) -> u64 {
        let cr = crate::constants::CR as i32;
        let lf = crate::constants::LF as i32;
        let undef = crate::constants::UNDEFINED;
        let lc = self.last_char;
        if lc == cr || lc == lf || lc == undef || lc == EOF {
            self.line_count
        } else {
            self.line_count + 1
        }
    }

    /// Return the current character position (total chars consumed).
    pub fn position(&self) -> u64 {
        self.position
    }

    /// Read a line, stripping the terminator. Returns None at EOF.
    pub fn read_line(&mut self) -> Result<Option<String>> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let cr = crate::constants::CR as i32;
        let lf = crate::constants::LF as i32;
        let mut buf = String::new();
        loop {
            let current = self.read()?;
            if current == cr {
                let next = self.peek()?;
                if next == lf {
                    self.read()?;
                }
                break;
            }
            if current == EOF || current == lf {
                break;
            }
            buf.push(char::from_u32(current as u32).unwrap_or('\0'));
        }
        Ok(Some(buf))
    }

    pub fn is_end_of_file(&self) -> bool {
        self.last_char == EOF
    }
}
