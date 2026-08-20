/// Token types (port of Token.Type enum in Token.java).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content; initialized state.
    Invalid,
    /// Token with content, at the beginning or middle of a line.
    Token,
    /// Token (which can have content) when end of file is reached.
    Eof,
    /// Token with content when end of a line is reached.
    EoRecord,
    /// Token is a comment line.
    Comment,
}

/// Internal token representation (port of Token.java).
pub struct Token {
    pub token_type: TokenType,
    pub content: String,
    pub is_ready: bool,
    pub is_quoted: bool,
}

impl Token {
    pub fn new() -> Self {
        Token {
            token_type: TokenType::Invalid,
            content: String::with_capacity(50),
            is_ready: false,
            is_quoted: false,
        }
    }

    pub fn reset(&mut self) {
        self.content.clear();
        self.token_type = TokenType::Invalid;
        self.is_ready = false;
        self.is_quoted = false;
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
