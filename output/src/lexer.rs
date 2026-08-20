use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::token::Token;

/// Lexer for CSV input, mirroring Java's `Lexer`.
///
/// Tokenises a character stream according to a `CsvFormat`.
pub struct Lexer<R: std::io::Read> {
    pub(crate) reader: R,
    pub(crate) format: CsvFormat,
}

impl<R: std::io::Read> Lexer<R> {
    /// Creates a new `Lexer`.
    pub fn new(reader: R, format: CsvFormat) -> Self {
        todo!()
    }

    /// Reads the next token from the input stream into `token`.
    pub fn next_token(&mut self, token: &mut Token) -> Result<&Token, CsvError> {
        todo!()
    }
}
