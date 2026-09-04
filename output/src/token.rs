use std::fmt;

/// Type of a parsed token, mirroring Java's `Token.Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content (initialized state).
    INVALID,
    /// Token with content, at beginning or in the middle of a line.
    TOKEN,
    /// Token (which can have content) when end of file is reached.
    EOF,
    /// Token with content when the end of a line is reached.
    EORECORD,
    /// Token is a comment line.
    COMMENT,
}

impl fmt::Display for TokenType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenType::INVALID => write!(f, "INVALID"),
            TokenType::TOKEN => write!(f, "TOKEN"),
            TokenType::EOF => write!(f, "EOF"),
            TokenType::EORECORD => write!(f, "EORECORD"),
            TokenType::COMMENT => write!(f, "COMMENT"),
        }
    }
}

/// Internal token representation — contract between the lexer and the parser.
///
/// Mirrors Java's `org.apache.commons.csv.Token`.
#[derive(Debug)]
pub struct Token {
    /// Token type.
    pub token_type: TokenType,
    /// The content buffer.
    pub content: String,
    /// Token ready flag: indicates a valid token with content.
    pub is_ready: bool,
}

impl Token {
    pub fn new() -> Self {
        Token {
            token_type: TokenType::INVALID,
            content: String::with_capacity(50),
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

/// Display matches Java's `toString()`: "TYPE [content]"
impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} [{}]", self.token_type, self.content)
    }
}
