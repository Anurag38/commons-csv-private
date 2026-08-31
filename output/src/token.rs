/// Internal token representation (mirrors Token.java).
/// This is the contract between the lexer and the parser.

/// Token type enumeration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content (initialized state).
    Invalid,
    /// Token with content, at the beginning or middle of a line.
    Token,
    /// Token when end of file is reached.
    Eof,
    /// Token with content when end of line is reached.
    EoRecord,
    /// Token is a comment line.
    Comment,
}

impl Default for TokenType {
    fn default() -> Self {
        TokenType::Invalid
    }
}

/// Internal token used as a contract between lexer and parser.
#[derive(Debug)]
pub struct Token {
    /// Token content buffer.
    pub content: String,
    /// Token type.
    pub token_type: TokenType,
    /// Token ready flag: indicates a valid token with content.
    pub is_ready: bool,
    /// Whether the token was enclosed in quotes.
    pub is_quoted: bool,
}

impl Default for Token {
    fn default() -> Self {
        Token {
            content: String::with_capacity(50),
            token_type: TokenType::Invalid,
            is_ready: false,
            is_quoted: false,
        }
    }
}

impl Token {
    /// Creates a new token in its initial (invalid) state.
    pub fn new() -> Self {
        Token::default()
    }

    /// Resets the token to its initial state (analogous to Token.reset() in Java).
    pub fn reset(&mut self) {
        self.content.clear();
        self.token_type = TokenType::Invalid;
        self.is_ready = false;
        self.is_quoted = false;
    }
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} [{}]", self.token_type, self.content)
    }
}
