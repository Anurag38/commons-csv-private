use std::io;

/// Buffered reader wrapper, mirroring Java's `ExtendedBufferedReader`.
///
/// Tracks character position and the last character read for use by the lexer.
pub struct ExtendedBufferedReader<R: io::Read> {
    inner: io::BufReader<R>,
    pub(crate) last_char: Option<char>,
    pub(crate) position: u64,
}

impl<R: io::Read> ExtendedBufferedReader<R> {
    /// Wraps a reader.
    pub fn new(reader: R) -> Self {
        todo!()
    }

    /// Reads the next character, or `None` at EOF.
    pub fn read_char(&mut self) -> Result<Option<char>, crate::error::CsvError> {
        todo!()
    }

    /// Peeks at the next character without consuming it.
    pub fn peek(&mut self) -> Result<Option<char>, crate::error::CsvError> {
        todo!()
    }

    /// Returns the 0-based character position in the stream.
    pub fn position(&self) -> u64 {
        todo!()
    }

    /// Returns the last character read, or `None` if nothing has been read.
    pub fn last_char(&self) -> Option<char> {
        todo!()
    }
}
