//! Internal token representation — contract between the lexer and the parser.

/// Token type variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content (initialized state).
    Invalid,
    /// Token with content, at the beginning or in the middle of a line.
    Token,
    /// Token (which can have content) when end of file is reached.
    Eof,
    /// Token with content when end of a line is reached.
    EoRecord,
    /// Token is a comment line.
    Comment,
}

impl std::fmt::Display for TokenType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            TokenType::Invalid => "INVALID",
            TokenType::Token => "TOKEN",
            TokenType::Eof => "EOF",
            TokenType::EoRecord => "EORECORD",
            TokenType::Comment => "COMMENT",
        };
        f.write_str(s)
    }
}

/// Internal token with a reusable content buffer.
#[derive(Debug)]
pub struct Token {
    /// Token type.
    pub token_type: TokenType,
    /// Content buffer (reused across tokens via `reset()`).
    pub content: String,
    /// Indicates a valid token with content (ready for the parser).
    pub is_ready: bool,
    /// Whether the token was quoted.
    pub is_quoted: bool,
}

impl Token {
    const DEFAULT_CAPACITY: usize = 50;

    pub fn new() -> Self {
        Token {
            token_type: TokenType::Invalid,
            content: String::with_capacity(Self::DEFAULT_CAPACITY),
            is_ready: false,
            is_quoted: false,
        }
    }

    /// Reset the token for reuse.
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
        write!(f, "{} [{}]", self.token_type, self.content)
    }
}
