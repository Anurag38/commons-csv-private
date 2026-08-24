use std::io::{self, BufReader, Read};
use crate::constants::UNDEFINED;

/// Buffered reader with lookahead, line/character/byte counting.
/// Analog of Java's ExtendedBufferedReader.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    /// The last character read (as i32; -1 = EOF, UNDEFINED = not yet read).
    last_char: i32,
    /// Current line number (1-based).
    line_number: u64,
    /// Total characters read.
    position: u64,
    /// Total bytes read.
    bytes_read: u64,
    /// Lookahead character buffer (None = not peeked).
    lookahead: Option<i32>,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Creates a new ExtendedBufferedReader wrapping the given reader.
    pub fn new(reader: R) -> Self {
        ExtendedBufferedReader {
            inner: BufReader::new(reader),
            last_char: UNDEFINED,
            line_number: 0,
            position: 0,
            bytes_read: 0,
            lookahead: None,
        }
    }

    /// Returns the last character returned by `read()`.
    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number.
    pub fn current_line_number(&self) -> u64 {
        self.line_number
    }

    /// Returns the number of characters read so far.
    pub fn position(&self) -> u64 {
        self.position
    }

    /// Returns the number of bytes read so far.
    pub fn bytes_read(&self) -> u64 {
        self.bytes_read
    }

    /// Reads the next character, returning its code point or -1 on EOF.
    pub fn read(&mut self) -> io::Result<i32> {
        todo!("ExtendedBufferedReader::read")
    }

    /// Peeks at the next character without consuming it.
    pub fn peek(&mut self) -> io::Result<i32> {
        todo!("ExtendedBufferedReader::peek")
    }

    /// Reads a full line (up to and including line terminator).
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        todo!("ExtendedBufferedReader::read_line")
    }

    /// Reads multiple characters into a buffer.
    pub fn read_buf(&mut self, buf: &mut [u8], offset: usize, len: usize) -> io::Result<usize> {
        todo!("ExtendedBufferedReader::read_buf")
    }

    /// Returns whether the reader is closed / exhausted.
    pub fn is_closed(&self) -> bool {
        todo!("ExtendedBufferedReader::is_closed")
    }
}
