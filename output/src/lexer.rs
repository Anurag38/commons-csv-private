use crate::error::Result;
use crate::format::CsvFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::Token;
use std::io::Read;

/// Tokenizer for CSV input, analogous to Java's Lexer.
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    format: CsvFormat,
    is_last_token_delimiter: bool,
}

impl<R: Read> Lexer<R> {
    /// Create a new Lexer for the given reader and format.
    pub fn new(reader: ExtendedBufferedReader<R>, format: CsvFormat) -> Self {
        Lexer {
            reader,
            format,
            is_last_token_delimiter: false,
        }
    }

    /// Read the next token from the input, reusing the provided Token object.
    /// The caller must reset the token before calling.
    pub fn next_token(&mut self, token: &mut Token) -> Result<()> {
        unimplemented!()
    }

    /// Returns the current line number.
    pub fn line_number(&self) -> u64 {
        self.reader.line_number()
    }

    /// Returns the current character position.
    pub fn character_position(&self) -> u64 {
        self.reader.position()
    }

    /// Close the underlying reader.
    pub fn close(self) -> Result<()> {
        unimplemented!()
    }
}
