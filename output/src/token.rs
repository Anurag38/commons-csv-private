/// The type of a CSV token produced by the lexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content; initial/reset state.
    Invalid,
    /// Token with content, at the beginning or in the middle of a line.
    Token,
    /// Token (which may have content) when the end of file is reached.
    Eof,
    /// Token with content when the end of a record (line) is reached.
    EoRecord,
    /// Token is a comment line.
    Comment,
}

/// Internal token representation used as a contract between the lexer and parser.
#[derive(Debug, Clone)]
pub struct Token {
    /// Token type.
    pub token_type: TokenType,
    /// The content of the token.
    pub content: String,
    /// Indicates a valid token with content (ready for the parser).
    pub is_ready: bool,
    /// Whether the token was quoted in the source.
    pub is_quoted: bool,
}

impl Token {
    /// Creates a new, empty token in the Invalid state.
    pub fn new() -> Self {
        Token {
            token_type: TokenType::Invalid,
            content: String::with_capacity(50),
            is_ready: false,
            is_quoted: false,
        }
    }

    /// Resets the token to its initial state, clearing content and flags.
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
