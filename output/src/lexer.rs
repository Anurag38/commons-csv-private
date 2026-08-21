use std::io::Read;
use crate::error::CsvResult;
use crate::format::CsvFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::Token;

/// Lexer that tokenizes a CSV input stream.
/// Ported from Lexer.java.
pub struct Lexer<R: Read> {
    pub(crate) reader: ExtendedBufferedReader<R>,
    pub(crate) format: CsvFormat,
}

impl<R: Read> Lexer<R> {
    /// Create a new Lexer over the given reader with the given format.
    pub fn new(reader: ExtendedBufferedReader<R>, format: CsvFormat) -> Self {
        Lexer { reader, format }
    }

    /// Read the next token into `token`, reusing its buffer.
    /// Returns the token type via mutation of `token`.
    pub fn next_token(&mut self, token: &mut Token) -> CsvResult<()> {
        unimplemented!("Lexer::next_token — implemented by t-lexer")
    }

    /// Returns the current line number.
    pub fn current_line_number(&self) -> i64 {
        self.reader.current_line_number()
    }

    /// Returns the current character position.
    pub fn character_position(&self) -> i64 {
        self.reader.position()
    }

    /// Returns true if there is no more input.
    pub fn is_closed(&mut self) -> bool {
        unimplemented!("Lexer::is_closed — implemented by t-lexer")
    }
}

impl<R: Read> Drop for Lexer<R> {
    fn drop(&mut self) {
        // nothing special needed
    }
}
