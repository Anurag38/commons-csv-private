// Port of Token.java
use std::fmt;

/// Token type enum matching Java Token.Type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content, i.e. is in its initialized state.
    INVALID,
    /// Token with content, at beginning or in the middle of a line.
    TOKEN,
    /// Token (which can have content) when the end of file is reached.
    EOF,
    /// Token with content when the end of a line is reached.
    EORECORD,
    /// Token is a comment line.
    COMMENT,
}

/// Initial capacity for token content buffer (matches Java INITIAL_TOKEN_LENGTH=50).
const INITIAL_TOKEN_LENGTH: usize = 50;

/// Internal token representation.
/// Contract between the lexer and the parser.
pub(crate) struct Token {
    pub token_type: TokenType,
    pub content: String,
    pub is_ready: bool,
}

impl Token {
    pub fn new() -> Self {
        Token {
            token_type: TokenType::INVALID,
            content: String::with_capacity(INITIAL_TOKEN_LENGTH),
            is_ready: false,
        }
    }

    pub fn reset(&mut self) {
        self.content.clear();
        self.token_type = TokenType::INVALID;
        self.is_ready = false;
    }
}

impl Default for Token {
    fn default() -> Self {
        Token::new()
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} [{}]", self.token_type, self.content)
    }
}
