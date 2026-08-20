use std::collections::VecDeque;
use std::io;

use crate::constants::{CR, LF, UNDEFINED};

/// EOF sentinel value (matches Java's IOUtils.EOF = -1).
pub const EOF: i32 = -1;

/// Saved state for mark/reset.
struct MarkState {
    last_char: i32,
    line_number: i64,
    position: i64,
}

/// A special buffered reader which supports sophisticated read access.
///
/// Mirrors Java's `ExtendedBufferedReader`. Tracks `last_char`, `line_number`,
/// and `position` (character count). Supports single-char `read()`, N-char
/// non-consuming `peek()`/`peek_buf()`, `read_line()`, and `mark()`/`reset()`.
///
/// Char values are `i32` with EOF = -1, UNDEFINED = -2.
pub struct ExtendedBufferedReader<R: io::Read> {
    inner: io::BufReader<R>,
    /// Lookahead buffer (peeked/unreturned chars)
    lookahead: VecDeque<i32>,
    /// Chars consumed since mark (for reset replay); None if no mark active.
    mark_buf: Option<Vec<i32>>,
    /// Saved state at mark() time.
    mark_state: Option<MarkState>,
    pub(crate) last_char: i32,
    line_number: i64,
    position: i64,
    closed: bool,
}

impl<R: io::Read> ExtendedBufferedReader<R> {
    /// Creates a new `ExtendedBufferedReader` wrapping the given reader.
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: io::BufReader::new(reader),
            lookahead: VecDeque::new(),
            mark_buf: None,
            mark_state: None,
            last_char: UNDEFINED,
            line_number: 0,
            position: 0,
            closed: false,
        }
    }

    /// Reads one char from the underlying source (or lookahead), returning EOF=-1 at end.
    fn fetch_one(&mut self) -> io::Result<i32> {
        if let Some(ch) = self.lookahead.pop_front() {
            return Ok(ch);
        }
        read_char_raw(&mut self.inner)
    }

    /// Returns the next character as i32 (EOF=-1) and advances position.
    /// Updates `last_char`, `line_number`, `position`.
    pub fn read(&mut self) -> Result<i32, crate::error::CsvError> {
        let current = self.fetch_one()?;
        // Track line numbers: increment on CR, on LF unless prev was CR, on EOF if last not CR/LF/EOF
        if current == CR as i32
            || (current == LF as i32 && self.last_char != CR as i32)
            || (current == EOF && self.last_char != CR as i32 && self.last_char != LF as i32 && self.last_char != EOF)
        {
            self.line_number += 1;
        }
        if let Some(ref mut mb) = self.mark_buf {
            mb.push(current);
        }
        self.last_char = current;
        self.position += 1;
        Ok(current)
    }

    /// Peeks at the next character without consuming it (returns EOF=-1 at end).
    pub fn peek(&mut self) -> Result<i32, crate::error::CsvError> {
        if let Some(&ch) = self.lookahead.front() {
            return Ok(ch);
        }
        let ch = read_char_raw(&mut self.inner)?;
        self.lookahead.push_back(ch);
        Ok(ch)
    }

    /// Fills `buf` with up to `buf.len()` chars from the lookahead without consuming.
    /// Chars that don't exist yet are fetched from inner. The chars remain available
    /// for future `read()` calls.
    pub fn peek_buf(&mut self, buf: &mut [char]) -> Result<(), crate::error::CsvError> {
        // Ensure we have enough chars in lookahead
        while self.lookahead.len() < buf.len() {
            let ch = read_char_raw(&mut self.inner)?;
            self.lookahead.push_back(ch);
            if ch == EOF {
                break;
            }
        }
        for (i, slot) in buf.iter_mut().enumerate() {
            *slot = if let Some(&ch) = self.lookahead.get(i) {
                if ch == EOF { '\0' } else { ch as u8 as char }
            } else {
                '\0'
            };
        }
        Ok(())
    }

    /// Reads up to `buf.len()` chars into `buf`, consuming them.
    /// Returns the number of chars read, or -1 (as i32 cast to usize wrapping, use carefully) at EOF.
    /// Mirrors Java's `read(char[], offset, len)` but returns `Result<i32, _>` (EOF=-1).
    pub fn read_buf(&mut self, buf: &mut [char]) -> Result<i32, crate::error::CsvError> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut count = 0i32;
        for slot in buf.iter_mut() {
            let ch = self.fetch_one()?;
            if ch == EOF {
                if count == 0 {
                    return Ok(EOF);
                }
                // push EOF back for next call
                self.lookahead.push_front(EOF);
                break;
            }
            *slot = ch as u8 as char; // safe for BMP chars used by CSV
            if let Some(ref mut mb) = self.mark_buf {
                mb.push(ch);
            }
            // track line number
            if ch == CR as i32
                || (ch == LF as i32 && self.last_char != CR as i32)
            {
                self.line_number += 1;
            }
            self.last_char = ch;
            self.position += 1;
            count += 1;
        }
        Ok(count)
    }

    /// Reads the next line, stripping the trailing line terminator.
    /// Returns `None` at EOF, or the line content (possibly empty).
    pub fn read_line(&mut self) -> Result<Option<String>, crate::error::CsvError> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let mut buf = String::with_capacity(128);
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
            buf.push(current as u8 as char);
        }
        Ok(Some(buf))
    }

    /// Returns the last character read (i32), or UNDEFINED if nothing read yet.
    pub fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number.
    /// If currently mid-line (last_char not CR/LF/UNDEFINED/EOF), adds 1.
    pub fn get_line_number(&self) -> i64 {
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

    /// Returns the raw line_number counter (for use in reset).
    fn line_number_raw(&self) -> i64 {
        self.line_number
    }

    /// Returns the character position (number of chars consumed).
    pub fn get_position(&self) -> i64 {
        self.position
    }

    /// Returns the byte position (mirrors char position; byte tracking out of scope).
    pub fn get_bytes_read(&self) -> i64 {
        self.position
    }

    /// Marks the current position for a subsequent `reset()`.
    pub fn mark(&mut self) {
        self.mark_state = Some(MarkState {
            last_char: self.last_char,
            line_number: self.line_number,
            position: self.position,
        });
        self.mark_buf = Some(Vec::new());
    }

    /// Resets the stream to the last `mark()` position.
    pub fn reset(&mut self) {
        if let (Some(state), Some(mb)) = (self.mark_state.take(), self.mark_buf.take()) {
            // Prepend saved chars back to lookahead (in order)
            for &ch in mb.iter().rev() {
                self.lookahead.push_front(ch);
            }
            self.last_char = state.last_char;
            self.line_number = state.line_number;
            self.position = state.position;
            // Re-save state for potential re-reset
            self.mark_state = Some(MarkState {
                last_char: state.last_char,
                line_number: state.line_number,
                position: state.position,
            });
            self.mark_buf = Some(Vec::new());
        }
    }

    /// Returns whether the stream is closed (last_char == EOF from close()).
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Closes the stream.
    pub fn close(&mut self) {
        self.last_char = EOF;
        self.closed = true;
    }
}

/// Reads one Unicode char from a BufRead, returning EOF=-1 at end of stream.
fn read_char_raw<R: io::Read>(reader: &mut io::BufReader<R>) -> io::Result<i32> {
    use std::io::Read;
    let mut first = [0u8; 1];
    match reader.read(&mut first)? {
        0 => return Ok(EOF),
        _ => {}
    }
    let b0 = first[0];
    if b0 < 0x80 {
        return Ok(b0 as i32);
    }
    let extra = if b0 >= 0xF0 {
        3
    } else if b0 >= 0xE0 {
        2
    } else {
        1
    };
    let mut rest = [0u8; 3];
    reader.read_exact(&mut rest[..extra])?;
    let mut bytes = [0u8; 4];
    bytes[0] = b0;
    bytes[1..=extra].copy_from_slice(&rest[..extra]);
    let s = std::str::from_utf8(&bytes[..=extra])
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(s.chars().next().unwrap() as i32)
}
