use std::fmt;

/// Token type, mirroring Java's Token.Type enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenType {
    /// Token has no valid content; initialized state.
    Invalid,
    /// Token with content, at beginning or in middle of a line.
    Token,
    /// Token (which can have content) when end of file is reached.
    Eof,
    /// Token with content when end of a line is reached.
    EoRecord,
    /// Token is a comment line.
    Comment,
}

impl fmt::Display for TokenType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            TokenType::Invalid => "INVALID",
            TokenType::Token => "TOKEN",
            TokenType::Eof => "EOF",
            TokenType::EoRecord => "EORECORD",
            TokenType::Comment => "COMMENT",
        };
        write!(f, "{}", s)
    }
}

/// Internal token representation used as a contract between the lexer and parser.
///
/// Mirrors Java's `Token` final class.
pub(crate) struct Token {
    /// Token type.
    pub(crate) token_type: TokenType,
    /// The content buffer (StringBuilder analogue).
    pub(crate) content: String,
    /// Token ready flag: indicates a valid token with content.
    pub(crate) is_ready: bool,
    /// Whether the token content was quoted.
    pub(crate) is_quoted: bool,
}

impl Token {
    /// Creates a new `Token` in the invalid/uninitialized state.
    pub(crate) fn new() -> Self {
        Token {
            token_type: TokenType::Invalid,
            content: String::with_capacity(50),
            is_ready: false,
            is_quoted: false,
        }
    }

    /// Resets this token to its initial state, preserving the allocated buffer.
    pub(crate) fn reset(&mut self) {
        self.content.clear();
        self.token_type = TokenType::Invalid;
        self.is_ready = false;
        self.is_quoted = false;
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Match Java toString: "TYPE [content]"
        write!(f, "{} [{}]", self.token_type, self.content)
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} [{}]", self.token_type, self.content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_token_has_invalid_type() {
        let t = Token::new();
        assert_eq!(t.token_type, TokenType::Invalid);
    }

    #[test]
    fn new_token_has_empty_content() {
        let t = Token::new();
        assert!(t.content.is_empty());
    }

    #[test]
    fn new_token_is_not_ready() {
        let t = Token::new();
        assert!(!t.is_ready);
    }

    #[test]
    fn new_token_is_not_quoted() {
        let t = Token::new();
        assert!(!t.is_quoted);
    }

    #[test]
    fn reset_clears_content_and_state() {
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
    fn display_matches_java_tostring_format() {
        let mut t = Token::new();
        t.token_type = TokenType::Token;
        t.content.push_str("hello");
        assert_eq!(format!("{}", t), "TOKEN [hello]");
    }

    #[test]
    fn display_invalid_empty_content() {
        let t = Token::new();
        assert_eq!(format!("{}", t), "INVALID []");
    }

    #[test]
    fn display_eof_type() {
        let mut t = Token::new();
        t.token_type = TokenType::Eof;
        assert_eq!(format!("{}", t), "EOF []");
    }

    #[test]
    fn display_eorecord_type() {
        let mut t = Token::new();
        t.token_type = TokenType::EoRecord;
        t.content.push_str("row");
        assert_eq!(format!("{}", t), "EORECORD [row]");
    }

    #[test]
    fn display_comment_type() {
        let mut t = Token::new();
        t.token_type = TokenType::Comment;
        t.content.push_str("# remark");
        assert_eq!(format!("{}", t), "COMMENT [# remark]");
    }

    #[test]
    fn debug_output_matches_display() {
        let mut t = Token::new();
        t.token_type = TokenType::Token;
        t.content.push_str("abc");
        assert_eq!(format!("{:?}", t), format!("{}", t));
    }

    #[test]
    fn all_token_types_roundtrip_display() {
        let cases = [
            (TokenType::Invalid, "INVALID"),
            (TokenType::Token, "TOKEN"),
            (TokenType::Eof, "EOF"),
            (TokenType::EoRecord, "EORECORD"),
            (TokenType::Comment, "COMMENT"),
        ];
        for (ty, expected) in &cases {
            assert_eq!(format!("{}", ty), *expected);
        }
    }

    #[test]
    fn reset_multiple_times_is_idempotent() {
        let mut t = Token::new();
        t.token_type = TokenType::Eof;
        t.content.push_str("data");
        t.is_ready = true;

        t.reset();
        t.reset();

        assert_eq!(t.token_type, TokenType::Invalid);
        assert!(t.content.is_empty());
        assert!(!t.is_ready);
        assert!(!t.is_quoted);
    }

    #[test]
    fn content_capacity_preserved_after_reset() {
        let mut t = Token::new();
        t.content.push_str("some content that grows the buffer");
        let cap_before = t.content.capacity();
        t.reset();
        // clear() keeps allocation; capacity should be >= 50 (initial) and >= prior
        assert!(t.content.capacity() >= 50);
        assert!(t.content.capacity() >= cap_before);
    }

    #[test]
    fn token_type_equality() {
        assert_eq!(TokenType::Invalid, TokenType::Invalid);
        assert_ne!(TokenType::Token, TokenType::Eof);
        assert_ne!(TokenType::EoRecord, TokenType::Comment);
    }

    #[test]
    fn is_quoted_flag_survives_until_reset() {
        let mut t = Token::new();
        t.is_quoted = true;
        assert!(t.is_quoted);
        t.reset();
        assert!(!t.is_quoted);
    }
}
