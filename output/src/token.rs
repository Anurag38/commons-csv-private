/// Token type — contract between lexer and parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content; initialized state.
    Invalid,
    /// Token with content, at beginning or in the middle of a line.
    Token,
    /// Token (which can have content) when the end of file is reached.
    Eof,
    /// Token with content when the end of a line is reached.
    EoRecord,
    /// Token is a comment line.
    Comment,
}

/// Internal token representation — contract between lexer and parser.
#[derive(Debug, Clone)]
pub struct Token {
    /// Token type.
    pub token_type: TokenType,
    /// The content buffer.
    pub content: String,
    /// Token ready flag: indicates a valid token with content (ready for the parser).
    pub is_ready: bool,
}

impl Token {
    /// Creates a new token in the INVALID / not-ready state.
    pub fn new() -> Self {
        Token {
            token_type: TokenType::Invalid,
            content: String::with_capacity(50),
            is_ready: false,
        }
    }

    /// Resets the token to its initial state (mirrors Token.reset() in Java).
    pub fn reset(&mut self) {
        self.content.clear();
        self.token_type = TokenType::Invalid;
        self.is_ready = false;
    }
}

impl Default for Token {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} [{}]", self.token_type, self.content)
    }
}
