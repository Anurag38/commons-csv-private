use std::io::Read;
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::Token;

/// Tokenizer for CSV input — analog of Java's Lexer.
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    format: CsvFormat,
}

impl<R: Read> Lexer<R> {
    /// Creates a new Lexer.
    pub fn new(reader: ExtendedBufferedReader<R>, format: CsvFormat) -> Self {
        Lexer { reader, format }
    }

    /// Returns a reference to the underlying format.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    /// Returns the current line number from the underlying reader.
    pub fn line_number(&self) -> u64 {
        self.reader.line_number()
    }

    /// Reads the next token into `token`. Returns a reference to the token.
    ///
    /// # Errors
    /// Returns `CsvError` on I/O failures.
    pub fn next_token(&mut self, token: &mut Token) -> Result<&Token, CsvError> {
        // Full implementation provided by the lexer task worker.
        let _ = token;
        unimplemented!("Lexer::next_token — implemented by lexer task")
    }
}
