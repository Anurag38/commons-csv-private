/// Internal token type — contract between Lexer and Parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content (initialized/reset state).
    Invalid,
    /// Token with content at the beginning or middle of a line.
    Token,
    /// Token (possibly with content) when end of file is reached.
    Eof,
    /// Token with content when end of a record/line is reached.
    EoRecord,
    /// Token is a comment line.
    Comment,
}

/// Internal token representation — contract between Lexer and Parser.
#[derive(Debug)]
pub struct Token {
    /// Token type.
    pub token_type: TokenType,
    /// Token content.
    pub content: String,
    /// Whether the token has valid content ready for the parser.
    pub is_ready: bool,
    /// Whether the token was quoted.
    pub is_quoted: bool,
}

impl Token {
    /// Creates a new, reset token.
    pub fn new() -> Self {
        Token {
            token_type: TokenType::Invalid,
            content: String::with_capacity(50),
            is_ready: false,
            is_quoted: false,
        }
    }

    /// Resets the token to initial state.
    pub fn reset(&mut self) {
        self.content.clear();
        self.token_type = TokenType::Invalid;
        self.is_ready = false;
        self.is_quoted = false;
    }
}

impl Default for Token {
    fn default() -> Self {
        Token::new()
    }
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} [{}]", self.token_type, self.content)
    }
}
