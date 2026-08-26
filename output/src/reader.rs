use crate::{CR, LF};

pub struct ExtendedBufferedReader {
    pub(crate) input: Vec<char>,
    pub(crate) pos: usize,
    pub(crate) last_char: Option<char>,
    pub(crate) line_number: i64,
    pub(crate) eof: bool,
}

pub fn new(input: &str) -> ExtendedBufferedReader {
    ExtendedBufferedReader {
        input: input.chars().collect(),
        pos: 0,
        last_char: None,  // UNDEFINED
        line_number: 0,
        eof: false,
    }
}

impl ExtendedBufferedReader {
    /// Read the next character. Returns None at EOF.
    /// Mirrors Java ExtendedBufferedReader.read() including line-number tracking.
    pub fn read(&mut self) -> Option<char> {
        if self.pos >= self.input.len() {
            // EOF: increment line_number once if not already done (Java does this for EOF)
            if !self.eof {
                // Java: current == EOF && lastChar != CR && lastChar != LF && lastChar != EOF
                if self.last_char != Some(CR) && self.last_char != Some(LF) {
                    self.line_number += 1;
                }
            }
            self.eof = true;
            self.last_char = None;
            return None;
        }
        let current = self.input[self.pos];
        self.pos += 1;
        // Java: if (current == CR || current == LF && lastChar != CR ...)
        if current == CR {
            self.line_number += 1;
        } else if current == LF && self.last_char != Some(CR) {
            self.line_number += 1;
        }
        self.eof = false;
        self.last_char = Some(current);
        Some(current)
    }

    /// Peek at the next character without consuming it.
    pub fn peek(&self) -> Option<char> {
        if self.pos < self.input.len() {
            Some(self.input[self.pos])
        } else {
            None
        }
    }

    /// Alias for peek().
    pub fn look_ahead(&self) -> Option<char> {
        self.peek()
    }

    /// Returns the last character read. None if at start (UNDEFINED) or after EOF.
    pub fn get_last_char(&self) -> Option<char> {
        self.last_char
    }

    /// Returns true if the last read() returned EOF.
    pub fn last_was_eof(&self) -> bool {
        self.eof
    }

    /// Read up to `buf.len()` upcoming characters into buf without consuming.
    /// Chars beyond EOF are filled with '\0'.
    pub fn peek_buf(&self, buf: &mut Vec<char>) {
        for i in 0..buf.len() {
            buf[i] = if self.pos + i < self.input.len() {
                self.input[self.pos + i]
            } else {
                '\0'
            };
        }
    }

    /// Consume exactly `n` characters. Returns false if EOF was hit before consuming all.
    pub fn read_n(&mut self, n: usize) -> bool {
        for _ in 0..n {
            if self.read().is_none() {
                return false;
            }
        }
        true
    }

    /// Read the next line, dropping EOL characters.
    /// Returns None at EOF. Mirrors Java ExtendedBufferedReader.readLine().
    pub fn read_line(&mut self) -> Option<String> {
        if self.peek().is_none() {
            return None;
        }
        let mut buffer = String::new();
        loop {
            let current = self.read();
            match current {
                None => break, // EOF
                Some(c) if c == CR => {
                    if self.peek() == Some(LF) {
                        self.read();
                    }
                    break;
                }
                Some(c) if c == LF => break,
                Some(c) => buffer.push(c),
            }
        }
        Some(buffer)
    }

    /// Returns the current line number (1-based during a line, increments at EOL).
    /// Mirrors Java ExtendedBufferedReader.getLineNumber().
    pub fn get_line_number(&self) -> i64 {
        // Java: if lastChar == CR || LF || UNDEFINED || EOF -> return lineNumber
        // else return lineNumber + 1
        match self.last_char {
            Some(c) if c == CR || c == LF => self.line_number,
            None => self.line_number, // UNDEFINED or EOF
            _ => self.line_number + 1,
        }
    }

    /// Returns the current character position (number of chars read so far).
    pub fn get_position(&self) -> i64 {
        self.pos as i64
    }
}
