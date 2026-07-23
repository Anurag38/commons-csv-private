/// Token types used as the contract between the lexer and the parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenType {
    /// Token has no valid content; initialized state.
    Invalid,
    /// Token with content, at the beginning or middle of a line.
    Token,
    /// Token (which can have content) when end-of-file is reached.
    Eof,
    /// Token with content when end-of-line is reached.
    EoRecord,
    /// Token is a comment line.
    Comment,
}

/// Internal token representation — contract between lexer and parser.
#[derive(Debug)]
pub(crate) struct Token {
    pub(crate) token_type: TokenType,
    /// Accumulated content for this token.
    pub(crate) content: String,
    /// Indicates a valid token with content, ready for the parser.
    pub(crate) is_ready: bool,
    pub(crate) is_quoted: bool,
}

impl Token {
    const DEFAULT_CAPACITY: usize = 50;

    pub(crate) fn new() -> Self {
        Token {
            token_type: TokenType::Invalid,
            content: String::with_capacity(Self::DEFAULT_CAPACITY),
            is_ready: false,
            is_quoted: false,
        }
    }

    /// Resets the token to its initial state, clearing content and flags.
    pub(crate) fn reset(&mut self) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_token_has_invalid_type_and_empty_content() {
        let t = Token::new();
        assert_eq!(t.token_type, TokenType::Invalid);
        assert!(t.content.is_empty());
        assert!(!t.is_ready);
        assert!(!t.is_quoted);
    }

    #[test]
    fn reset_clears_all_fields() {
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
    fn display_format_matches_java_pattern() {
        let mut t = Token::new();
        t.token_type = TokenType::Token;
        t.content.push_str("foo");
        assert_eq!(t.to_string(), "Token [foo]");
    }

    #[test]
    fn display_eof_empty_content() {
        let mut t = Token::new();
        t.token_type = TokenType::Eof;
        assert_eq!(t.to_string(), "Eof []");
    }

    #[test]
    fn all_token_types_are_distinct() {
        let types = [
            TokenType::Invalid,
            TokenType::Token,
            TokenType::Eof,
            TokenType::EoRecord,
            TokenType::Comment,
        ];
        for (i, a) in types.iter().enumerate() {
            for (j, b) in types.iter().enumerate() {
                if i == j {
                    assert_eq!(a, b);
                } else {
                    assert_ne!(a, b);
                }
            }
        }
    }

    #[test]
    fn content_capacity_hint_is_set() {
        let t = Token::new();
        assert!(t.content.capacity() >= Token::DEFAULT_CAPACITY);
    }
}
