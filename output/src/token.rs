/// Token types mirroring Token.Type in Java.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// An invalid token.
    Invalid,
    /// A normal token.
    Token,
    /// End of file.
    Eof,
    /// End of record.
    EoRecord,
    /// A comment token.
    Comment,
}

/// Mirrors org.apache.commons.csv.Token.
pub struct Token {
    pub token_type: TokenType,
    pub content: String,
    pub is_ready: bool,
}

impl Token {
    pub fn new() -> Self {
        Token {
            token_type: TokenType::Invalid,
            content: String::with_capacity(50),
            is_ready: false,
        }
    }

    pub fn reset(&mut self) {
        self.content.clear();
        self.token_type = TokenType::Invalid;
        self.is_ready = false;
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

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} [{}]", self.token_type, self.content)
    }
}
