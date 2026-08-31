/// Token type for lexer output.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TokenType {
    /// An invalid/uninitialized token.
    Invalid,
    /// A regular token (field value).
    Token,
    /// End of file.
    Eof,
    /// End of record.
    EoRecord,
    /// A comment line.
    Comment,
}

/// A reusable token buffer used by the lexer/parser.
pub(crate) struct Token {
    /// The token's string content.
    pub content: String,
    /// The type of this token.
    pub ttype: TokenType,
    /// Whether this token is ready for consumption.
    pub is_ready: bool,
    /// Whether this token was quoted.
    pub is_quoted: bool,
}

impl Token {
    pub fn new() -> Self {
        Token {
            content: String::new(),
            ttype: TokenType::Invalid,
            is_ready: false,
            is_quoted: false,
        }
    }

    /// Reset the token for reuse.
    pub fn reset(&mut self) {
        // If content was taken via mem::take, re-create it with reasonable capacity.
        if self.content.capacity() == 0 {
            self.content = String::with_capacity(64);
        } else {
            self.content.clear();
        }
        self.ttype = TokenType::Invalid;
        self.is_ready = false;
        self.is_quoted = false;
    }
}
