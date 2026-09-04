use std::io::{BufRead, BufReader, Read};
use crate::constants::{CR, LF, END_OF_STREAM, UNDEFINED};
use crate::error::CsvError;

/// Extended buffered reader with look-ahead, position counting, and EOL tracking.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    position: u64,
    eol_counter: u64,
    last_char: i32,
    closed: bool,
}

impl<R: Read> ExtendedBufferedReader<R> {
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            position: 0,
            eol_counter: 0,
            last_char: UNDEFINED,
            closed: false,
        }
    }

    /// Read the next character, returning END_OF_STREAM at EOF.
    pub fn read(&mut self) -> Result<i32, CsvError> {
        let ch = self.read_char()?;
        if ch == CR as i32 || (ch == LF as i32 && self.last_char != CR as i32) {
            self.eol_counter += 1;
        }
        self.last_char = ch;
        self.position += 1;
        Ok(ch)
    }

    fn read_char(&mut self) -> Result<i32, CsvError> {
        let mut buf = [0u8; 1];
        match self.inner.read(&mut buf) {
            Ok(0) => Ok(END_OF_STREAM),
            Ok(_) => {
                // Handle multi-byte UTF-8
                let b = buf[0];
                if b < 0x80 {
                    Ok(b as i32)
                } else {
                    // Multi-byte: figure out how many bytes
                    let (extra, start) = if b & 0xE0 == 0xC0 {
                        (1, (b & 0x1F) as u32)
                    } else if b & 0xF0 == 0xE0 {
                        (2, (b & 0x0F) as u32)
                    } else {
                        (3, (b & 0x07) as u32)
                    };
                    let mut codepoint = start;
                    for _ in 0..extra {
                        let mut cont = [0u8; 1];
                        self.inner.read_exact(&mut cont).map_err(CsvError::Io)?;
                        codepoint = (codepoint << 6) | (cont[0] & 0x3F) as u32;
                    }
                    Ok(codepoint as i32)
                }
            }
            Err(e) => Err(CsvError::Io(e)),
        }
    }

    /// Read into a char buffer, returning number of chars read or -1 at EOF.
    pub fn read_into(&mut self, buf: &mut Vec<char>, offset: usize, length: usize) -> Result<i64, CsvError> {
        if length == 0 {
            return Ok(0);
        }
        // Ensure buf is large enough
        while buf.len() < offset + length {
            buf.push('\0');
        }
        let mut count = 0usize;
        for i in offset..offset + length {
            let ch = self.read_char()?;
            if ch == END_OF_STREAM {
                if count == 0 {
                    self.last_char = END_OF_STREAM;
                    return Ok(-1);
                }
                break;
            }
            let c = char::from_u32(ch as u32).unwrap_or('\0');
            buf[i] = c;
            count += 1;
            if c == LF {
                if (i > offset && buf[i - 1] != CR) || (i == offset && self.last_char != CR as i32) {
                    self.eol_counter += 1;
                }
            } else if c == CR {
                self.eol_counter += 1;
            }
        }
        if count > 0 {
            self.last_char = buf[offset + count - 1] as i32;
        }
        self.position += count as u64;
        Ok(count as i64)
    }

    /// Look ahead one character without consuming it.
    pub fn peek(&mut self) -> Result<i32, CsvError> {
        // Use fill_buf to peek
        let ch = {
            let available = self.inner.fill_buf().map_err(CsvError::Io)?;
            if available.is_empty() {
                END_OF_STREAM
            } else {
                let b = available[0];
                if b < 0x80 {
                    b as i32
                } else {
                    // For multi-byte chars, we need enough bytes
                    // Read the full char from available bytes
                    let (extra, start) = if b & 0xE0 == 0xC0 {
                        (1usize, (b & 0x1F) as u32)
                    } else if b & 0xF0 == 0xE0 {
                        (2usize, (b & 0x0F) as u32)
                    } else {
                        (3usize, (b & 0x07) as u32)
                    };
                    if available.len() < 1 + extra {
                        // Not enough buffered — fallback: just return first byte
                        b as i32
                    } else {
                        let mut codepoint = start;
                        for j in 1..=extra {
                            codepoint = (codepoint << 6) | (available[j] & 0x3F) as u32;
                        }
                        codepoint as i32
                    }
                }
            }
        };
        Ok(ch)
    }

    /// Return the current character position.
    pub fn get_position(&self) -> u64 {
        self.position
    }

    /// Return the last character read.
    pub fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Return the current line number (matches Java semantics).
    /// If lastChar is CR/LF/UNDEFINED/END_OF_STREAM, return eolCounter.
    /// Otherwise return eolCounter + 1.
    pub fn get_current_line_number(&self) -> u64 {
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

    /// Read a line, dropping terminators. Sets lastChar to LF or END_OF_STREAM.
    pub fn read_line(&mut self) -> Result<Option<String>, CsvError> {
        let mut line = String::new();
        let n = self.inner.read_line(&mut line).map_err(CsvError::Io)?;
        if n == 0 {
            self.last_char = END_OF_STREAM;
            return Ok(None);
        }
        // Java's ExtendedBufferedReader.readLine() does NOT update position —
        // only the leading char already consumed by read() counted.  Do not
        // increment position here so that character-position semantics match Java.
        // Strip trailing CR/LF
        let stripped = line.trim_end_matches(|c| c == '\r' || c == '\n').to_string();
        self.last_char = LF as i32;
        self.eol_counter += 1;
        Ok(Some(stripped))
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn close(&mut self) {
        self.closed = true;
        self.last_char = END_OF_STREAM;
    }
}
