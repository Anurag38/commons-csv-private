use std::io::Read;
use crate::error::Result;
use crate::format::CsvFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};

/// CSV tokenizer (lexer) state machine. Analog of Java's Lexer.
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    format: CsvFormat,
    first_eol: Option<String>,
    is_last_token_delimiter: bool,
}

impl<R: Read> Lexer<R> {
    /// Creates a new Lexer reading from the given reader with the specified format.
    pub fn new(format: CsvFormat, reader: ExtendedBufferedReader<R>) -> Self {
        Lexer {
            reader,
            format,
            first_eol: None,
            is_last_token_delimiter: false,
        }
    }

    /// Returns the first end-of-line sequence encountered, if any.
    pub fn first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Returns whether the last token was followed by a delimiter.
    pub fn is_last_token_delimiter(&self) -> bool {
        self.is_last_token_delimiter
    }

    /// Returns whether the reader is closed.
    pub fn is_closed(&self) -> bool {
        todo!("Lexer::is_closed")
    }

    /// Returns the current line number in the underlying reader.
    pub fn current_line_number(&self) -> u64 {
        todo!("Lexer::current_line_number")
    }

    /// Returns the number of characters read so far.
    pub fn character_position(&self) -> u64 {
        todo!("Lexer::character_position")
    }

    /// Returns the number of bytes read so far.
    pub fn bytes_read(&self) -> u64 {
        todo!("Lexer::bytes_read")
    }

    /// Reads the next token from the input, filling `token`.
    pub fn next_token(&mut self, token: &mut Token) -> Result<()> {
        todo!("Lexer::next_token")
    }

    /// Returns whether `ch` is the start of a comment.
    pub fn is_comment_start(&self, ch: i32) -> bool {
        todo!("Lexer::is_comment_start")
    }

    /// Returns whether `ch` is the delimiter (or start of multi-char delimiter).
    pub fn is_delimiter(&mut self, ch: i32) -> Result<bool> {
        todo!("Lexer::is_delimiter")
    }

    /// Returns whether `ch` signals end of file.
    pub fn is_end_of_file(&self, ch: i32) -> bool {
        todo!("Lexer::is_end_of_file")
    }

    /// Returns whether `ch` is the escape character.
    pub fn is_escape(&self, ch: i32) -> bool {
        todo!("Lexer::is_escape")
    }

    /// Returns whether `ch` is the quote character.
    pub fn is_quote_char(&self, ch: i32) -> bool {
        todo!("Lexer::is_quote_char")
    }

    /// Returns whether `ch` is the start of a line.
    pub fn is_start_of_line(&self, ch: i32) -> bool {
        todo!("Lexer::is_start_of_line")
    }

    /// Reads an end-of-line sequence, returning true if one was consumed.
    pub fn read_end_of_line(&mut self, ch: i32) -> Result<bool> {
        todo!("Lexer::read_end_of_line")
    }

    /// Closes the underlying reader.
    pub fn close(&mut self) -> Result<()> {
        todo!("Lexer::close")
    }
}
