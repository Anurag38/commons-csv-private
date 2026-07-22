/// Internal token representation used as contract between the lexer and the parser.
pub(crate) struct Token {
    pub(crate) token_type: Type,
    pub(crate) content: String,
    pub(crate) is_ready: bool,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Type {
    /// Token has no valid content, i.e. is in its initialized state.
    Invalid,
    /// Token with content, at beginning or in the middle of a line.
    Token,
    /// Token (which can have content) when the end of file is reached.
    Eof,
    /// Token with content when the end of a line is reached.
    Eorecord,
    /// Token is a comment line.
    Comment,
}

impl Token {
    const INITIAL_TOKEN_LENGTH: usize = 50;

    pub(crate) fn new() -> Self {
        Token {
            token_type: Type::Invalid,
            content: String::with_capacity(Self::INITIAL_TOKEN_LENGTH),
            is_ready: false,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.content.clear();
        self.token_type = Type::Invalid;
        self.is_ready = false;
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
    fn test_new_token_defaults() {
        let token = Token::new();
        assert_eq!(token.token_type, Type::Invalid);
        assert_eq!(token.content, "");
        assert!(!token.is_ready);
    }

    #[test]
    fn test_reset_clears_fields() {
        let mut token = Token::new();
        token.token_type = Type::Token;
        token.content.push_str("hello");
        token.is_ready = true;

        token.reset();

        assert_eq!(token.token_type, Type::Invalid);
        assert_eq!(token.content, "");
        assert!(!token.is_ready);
    }

    #[test]
    fn test_type_variants() {
        let variants = [
            Type::Invalid,
            Type::Token,
            Type::Eof,
            Type::Eorecord,
            Type::Comment,
        ];
        assert_eq!(variants.len(), 5);
    }

    #[test]
    fn test_display_format() {
        let mut token = Token::new();
        token.token_type = Type::Token;
        token.content.push_str("foo");
        assert_eq!(token.to_string(), "Token [foo]");
    }

    #[test]
    fn test_content_capacity_preserved_after_reset() {
        let mut token = Token::new();
        token.content.push_str("some content");
        token.reset();
        assert_eq!(token.content, "");
        // capacity should be >= initial
        assert!(token.content.capacity() >= Token::INITIAL_TOKEN_LENGTH);
    }
}
