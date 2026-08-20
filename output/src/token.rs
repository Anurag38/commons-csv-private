/// Classification of a lexed token.
///
/// Maps to Java's `Token.Type` inner enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content; initial/reset state.
    Invalid,

    /// Token with content at the beginning or in the middle of a line.
    Token,

    /// Token (which can have content) when the end of file is reached.
    Eof,

    /// Token with content when the end of a line is reached.
    EoRecord,

    /// Token is a comment line.
    Comment,
}

/// Internal token representation used as a contract between the lexer and
/// the parser.
///
/// Maps to Java's `Token` class in Apache Commons CSV.
#[derive(Debug)]
pub struct Token {
    /// Accumulated token content.
    pub content: String,

    /// Token type classification.
    pub type_: TokenType,

    /// Indicates a valid token with content, ready for the parser.
    pub is_ready: bool,

    /// Whether the token was enclosed in quote characters.
    pub is_quoted: bool,
}

impl Token {
    /// Creates a new `Token` in the initial (Invalid) state.
    pub fn new() -> Self {
        Token {
            content: String::with_capacity(50),
            type_: TokenType::Invalid,
            is_ready: false,
            is_quoted: false,
        }
    }

    /// Resets the token to its initial state so it can be reused.
    pub fn reset(&mut self) {
        self.content.clear();
        self.type_ = TokenType::Invalid;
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
        write!(f, "{:?} [{}]", self.type_, self.content)
    }
}
