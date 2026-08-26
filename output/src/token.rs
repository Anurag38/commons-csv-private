#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    Invalid,
    Token,
    EoRecord,
    Eof,
    Comment,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub ttype: TokenType,
    pub content: String,
    pub is_ready: bool,
    pub is_quoted: bool,
}

pub fn new() -> Token {
    Token {
        ttype: TokenType::Invalid,
        content: String::new(),
        is_ready: false,
        is_quoted: false,
    }
}

impl Token {
    pub fn reset(&mut self) {
        self.ttype = TokenType::Invalid;
        self.content.clear();
        self.is_ready = false;
        self.is_quoted = false;
    }
}
