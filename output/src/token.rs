/// Internal token representation — the contract between Lexer and Parser
/// (ported from Token.java).

/// Token type discriminant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content (initialized / invalid state).
    INVALID,
    /// Token with content, at the beginning or in the middle of a line.
    TOKEN,
    /// Token (which can have content) when the end of file is reached.
    EOF,
    /// Token with content when the end of a line is reached.
    EORECORD,
    /// Token is a comment line.
    COMMENT,
}

/// A single lexed token, reused across calls via `reset()`.
#[derive(Debug)]
pub struct Token {
    /// Token type.
    pub token_type: TokenType,
    /// Accumulated content of the token.
    pub content: String,
    /// Indicates a valid token with content (ready for the parser).
    pub is_ready: bool,
    /// Whether the token was quoted.
    pub is_quoted: bool,
}

impl Default for Token {
    fn default() -> Self {
        Token {
            token_type: TokenType::INVALID,
            content: String::with_capacity(50),
            is_ready: false,
            is_quoted: false,
        }
    }
}

impl Token {
    /// Create a new empty token.
    pub fn new() -> Self {
        Token::default()
    }

    /// Reset the token to its initial (INVALID) state, clearing content.
    pub fn reset(&mut self) {
        self.content.clear();
        self.token_type = TokenType::INVALID;
        self.is_ready = false;
        self.is_quoted = false;
    }
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} [{}]", self.token_type, self.content)
    }
}
