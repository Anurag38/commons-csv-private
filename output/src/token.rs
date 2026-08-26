/// Token type produced by the Lexer — mirrors Java Token.Type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content (initialized state). Java: INVALID.
    Invalid,
    /// Token is a comment line. Java: COMMENT.
    Comment,
    /// A field token at the beginning or middle of a line. Java: TOKEN.
    Token,
    /// Token when the end of a line is reached. Java: EORECORD.
    Eorec,
    /// Token when the end of file is reached. Java: EOF.
    Eof,
}

/// A lexer token with its content and metadata.
/// Mirrors Java Token (crate-internal, but pub for the parser).
#[derive(Debug, Clone)]
pub struct Token {
    /// Token type.
    pub token_type: TokenType,
    /// The content buffer.
    pub content: String,
    /// Token ready flag: indicates a valid token with content.
    pub is_ready: bool,
    /// Whether the token was quoted.
    pub is_quoted: bool,
}

impl Token {
    /// Creates a new Token in the INVALID/unready state.
    pub fn new() -> Self {
        Token {
            token_type: TokenType::Invalid,
            content: String::with_capacity(50),
            is_ready: false,
            is_quoted: false,
        }
    }

    /// Resets the token to initial state (mirrors Java Token.reset()).
    pub fn reset(&mut self) {
        self.token_type = TokenType::Invalid;
        self.content.clear();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_default_state() {
        let t = Token::new();
        assert_eq!(t.token_type, TokenType::Invalid);
        assert!(t.content.is_empty());
        assert!(!t.is_ready);
        assert!(!t.is_quoted);
    }

    #[test]
    fn test_token_reset() {
        let mut t = Token::new();
        t.token_type = TokenType::Token;
        t.content.push_str("hello");
        t.is_ready = true;
        t.is_quoted = true;
        t.reset();
        assert_eq!(t.token_type, TokenType::Invalid);
        assert!(t.content.is_empty());
        assert!(!t.is_ready);
        assert!(!t.is_quoted);
    }

    #[test]
    fn test_token_type_variants() {
        // All five variants must exist (mirrors Java's INVALID, COMMENT, TOKEN, EORECORD, EOF)
        let _ = TokenType::Invalid;
        let _ = TokenType::Comment;
        let _ = TokenType::Token;
        let _ = TokenType::Eorec;
        let _ = TokenType::Eof;
    }

    #[test]
    fn test_token_display() {
        let mut t = Token::new();
        t.token_type = TokenType::Token;
        t.content.push_str("abc");
        let s = format!("{}", t);
        assert!(s.contains("abc"));
    }
}
