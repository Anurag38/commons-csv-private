use std::fmt;

/// Token types — mirrors Token.Type in Token.java.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Type {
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

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Invalid => write!(f, "INVALID"),
            Type::Token => write!(f, "TOKEN"),
            Type::Eof => write!(f, "EOF"),
            Type::EoRecord => write!(f, "EORECORD"),
            Type::Comment => write!(f, "COMMENT"),
        }
    }
}

/// Internal token representation — contract between the lexer and the parser.
///
/// Mirrors `Token` in Token.java.
#[derive(Debug, Clone)]
pub(crate) struct Token {
    pub(crate) token_type: Type,
    /// The content buffer (mirrors `StringBuilder content`).
    pub(crate) content: String,
    /// Indicates a valid token with content, ready for the parser.
    pub(crate) is_ready: bool,
    pub(crate) is_quoted: bool,
}

impl Token {
    /// DEFAULT_CAPACITY from Token.java.
    const DEFAULT_CAPACITY: usize = 50;

    pub(crate) fn new() -> Self {
        Token {
            token_type: Type::Invalid,
            content: String::with_capacity(Self::DEFAULT_CAPACITY),
            is_ready: false,
            is_quoted: false,
        }
    }

    /// Reset the token to its initial (INVALID) state — mirrors `Token.reset()`.
    pub(crate) fn reset(&mut self) {
        self.content.clear();
        self.token_type = Type::Invalid;
        self.is_ready = false;
        self.is_quoted = false;
    }
}

impl Default for Token {
    fn default() -> Self {
        Self::new()
    }
}

/// Mirrors `Token.toString()`: "{type} [{content}]"
impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} [{}]", self.token_type, self.content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_token_is_invalid() {
        let t = Token::new();
        assert_eq!(t.token_type, Type::Invalid);
        assert!(t.content.is_empty());
        assert!(!t.is_ready);
        assert!(!t.is_quoted);
    }

    #[test]
    fn new_token_content_has_default_capacity() {
        let t = Token::new();
        // capacity is at least DEFAULT_CAPACITY (may be rounded up by allocator)
        assert!(t.content.capacity() >= Token::DEFAULT_CAPACITY);
    }

    #[test]
    fn reset_clears_all_fields() {
        let mut t = Token::new();
        t.token_type = Type::Token;
        t.content.push_str("hello");
        t.is_ready = true;
        t.is_quoted = true;

        t.reset();

        assert_eq!(t.token_type, Type::Invalid);
        assert!(t.content.is_empty());
        assert!(!t.is_ready);
        assert!(!t.is_quoted);
    }

    #[test]
    fn reset_on_fresh_token_is_idempotent() {
        let mut t = Token::new();
        t.reset();
        assert_eq!(t.token_type, Type::Invalid);
        assert!(t.content.is_empty());
        assert!(!t.is_ready);
        assert!(!t.is_quoted);
    }

    #[test]
    fn display_matches_java_tostring() {
        let mut t = Token::new();
        // INVALID state
        assert_eq!(t.to_string(), "INVALID []");

        t.token_type = Type::Token;
        t.content.push_str("foo");
        assert_eq!(t.to_string(), "TOKEN [foo]");

        t.token_type = Type::Eof;
        t.content.clear();
        assert_eq!(t.to_string(), "EOF []");

        t.token_type = Type::EoRecord;
        t.content.push_str("bar");
        assert_eq!(t.to_string(), "EORECORD [bar]");

        t.token_type = Type::Comment;
        t.content.clear();
        t.content.push_str("# note");
        assert_eq!(t.to_string(), "COMMENT [# note]");
    }

    #[test]
    fn type_display_values() {
        assert_eq!(Type::Invalid.to_string(), "INVALID");
        assert_eq!(Type::Token.to_string(), "TOKEN");
        assert_eq!(Type::Eof.to_string(), "EOF");
        assert_eq!(Type::EoRecord.to_string(), "EORECORD");
        assert_eq!(Type::Comment.to_string(), "COMMENT");
    }

    #[test]
    fn type_equality() {
        assert_eq!(Type::Invalid, Type::Invalid);
        assert_ne!(Type::Invalid, Type::Token);
        assert_ne!(Type::Eof, Type::EoRecord);
    }

    #[test]
    fn token_clone_is_independent() {
        let mut t = Token::new();
        t.token_type = Type::Token;
        t.content.push_str("original");
        t.is_ready = true;

        let mut cloned = t.clone();
        cloned.content.push_str("_modified");
        cloned.is_ready = false;

        // Original unchanged
        assert_eq!(t.content, "original");
        assert!(t.is_ready);
        // Clone has the modified values
        assert_eq!(cloned.content, "original_modified");
        assert!(!cloned.is_ready);
    }

    #[test]
    fn default_equals_new() {
        let a = Token::new();
        let b = Token::default();
        assert_eq!(a.token_type, b.token_type);
        assert_eq!(a.content, b.content);
        assert_eq!(a.is_ready, b.is_ready);
        assert_eq!(a.is_quoted, b.is_quoted);
    }
}
