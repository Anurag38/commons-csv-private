use crate::{CR, LF};

/// Internal state of the last character read.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum CharState {
    /// No character has been read yet (UNDEFINED in Java).
    Undefined,
    /// End of file was reached.
    Eof,
    /// A real character was read.
    Ch(char),
}

impl CharState {
    pub(crate) fn is_start_of_line(self) -> bool {
        matches!(self, CharState::Undefined | CharState::Ch('\r') | CharState::Ch('\n'))
    }
    pub(crate) fn is_eof(self) -> bool {
        self == CharState::Eof
    }
}

pub struct ExtendedBufferedReader {
    pub(crate) input: Vec<char>,
    pub(crate) pos: usize,
    /// Last char as Option<char> — for scaffold API compatibility.
    pub(crate) last_char: Option<char>,
    /// Line number — starts at 0 (matches Java). Incremented on CR, LF (not after CR), EOF (not after CR/LF/EOF).
    pub(crate) line_number: i64,
    /// Full last-char state including EOF/Undefined distinction.
    pub(crate) last_state: CharState,
    /// Total number of characters consumed (including EOF reads).
    pub(crate) position: i64,
}

pub fn new(input: &str) -> ExtendedBufferedReader {
    ExtendedBufferedReader {
        input: input.chars().collect(),
        pos: 0,
        last_char: None,
        line_number: 0,
        last_state: CharState::Undefined,
        position: 0,
    }
}

impl ExtendedBufferedReader {
    /// Read the next character. Returns None on EOF.
    /// Mirrors Java ExtendedBufferedReader.read():
    ///   if (current == CR || current == LF && lastChar != CR
    ///       || current == EOF && lastChar != CR && lastChar != LF && lastChar != EOF)
    ///     lineNumber++
    pub fn read(&mut self) -> Option<char> {
        if self.pos >= self.input.len() {
            // EOF
            let last = self.last_state;
            match last {
                CharState::Ch(c) if c == CR || c == LF => {}
                CharState::Eof => {}
                _ => {
                    self.line_number += 1;
                }
            }
            self.last_state = CharState::Eof;
            self.last_char = None;
            self.position += 1;
            return None;
        }
        let c = self.input[self.pos];
        self.pos += 1;
        self.position += 1;

        // Java: if (current == CR || current == LF && lastChar != CR || ...)
        // Operator precedence: CR || (LF && lastChar != CR)
        if c == CR {
            self.line_number += 1;
        } else if c == LF && self.last_state != CharState::Ch(CR) {
            self.line_number += 1;
        }

        self.last_state = CharState::Ch(c);
        self.last_char = Some(c);
        Some(c)
    }

    /// Peek at the next character without consuming it. Returns None on EOF.
    pub fn peek(&self) -> Option<char> {
        self.input.get(self.pos).copied()
    }

    /// Alias for peek.
    pub fn look_ahead(&self) -> Option<char> {
        self.peek()
    }

    /// Returns the last character read, or None if no character has been read yet or EOF.
    pub fn get_last_char(&self) -> Option<char> {
        self.last_char
    }

    /// Read a line without the line terminator.
    /// Returns None if already at EOF before reading.
    pub fn read_line(&mut self) -> Option<String> {
        if self.peek().is_none() {
            return None;
        }
        let mut buf = String::new();
        loop {
            let c = self.read();
            match c {
                None => break,
                Some(CR) => {
                    if self.peek() == Some(LF) {
                        self.read();
                    }
                    break;
                }
                Some(LF) => break,
                Some(ch) => buf.push(ch),
            }
        }
        Some(buf)
    }

    /// Returns the current line number (1-based, matches Java getLineNumber()).
    /// Java: if lastChar is CR/LF/UNDEFINED/EOF → return lineNumber
    ///       else → return lineNumber + 1
    pub fn get_line_number(&self) -> i64 {
        match self.last_state {
            CharState::Undefined | CharState::Eof => self.line_number,
            CharState::Ch(c) if c == CR || c == LF => self.line_number,
            _ => self.line_number + 1,
        }
    }

    /// Returns total character position.
    pub fn get_position(&self) -> i64 {
        self.position
    }

    /// Peek into a buffer of n characters without consuming them.
    pub(crate) fn peek_buf(&self, buf: &mut [char]) {
        for (i, slot) in buf.iter_mut().enumerate() {
            *slot = self.input.get(self.pos + i).copied().unwrap_or('\0');
        }
    }

    /// Read exactly buf.len() characters into buf.
    /// Returns Some(n) where n is number of chars read, or None if already at EOF.
    pub(crate) fn read_buf(&mut self, buf: &mut [char]) -> Option<usize> {
        if self.pos >= self.input.len() {
            return None;
        }
        let n = buf.len().min(self.input.len() - self.pos);
        if n == 0 {
            return None;
        }
        for i in 0..n {
            // use read() to get proper line counting
            match self.read() {
                Some(c) => buf[i] = c,
                None => return if i == 0 { None } else { Some(i) },
            }
        }
        Some(n)
    }
}
