/// Token type variants, analogous to Java's Token.Type enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content (initialized state).
    Invalid,
    /// Token with content, at the beginning or in the middle of a line.
    Token,
    /// Token (which can have content) when the end of file is reached.
    Eof,
    /// Token with content when the end of a line is reached.
    EoRecord,
    /// Token is a comment line.
    Comment,
}

/// Internal token representation, used as a contract between the lexer and the parser.
#[derive(Debug, Clone)]
pub struct Token {
    /// Token type.
    pub type_: TokenType,
    /// The content buffer.
    pub content: String,
    /// Token ready flag: indicates a valid token with content (ready for the parser).
    pub is_ready: bool,
    /// Whether the token was quoted.
    pub is_quoted: bool,
}

impl Token {
    /// Create a new, empty Token in the Invalid/not-ready state.
    pub fn new() -> Self {
        Token {
            type_: TokenType::Invalid,
            content: String::with_capacity(50),
            is_ready: false,
            is_quoted: false,
        }
    }

    /// Reset this token to its initial state (mirrors Java Token.reset()).
    pub fn reset(&mut self) {
        self.content.clear();
        self.type_ = TokenType::Invalid;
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
        write!(f, "{:?} [{}]", self.type_, self.content)
    }
}
