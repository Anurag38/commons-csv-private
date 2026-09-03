// SCAFFOLD STUB - replaced by t-001 tokenizer

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenType {
    TOKEN,
    EORECORD,
    EOF,
    COMMENT,
    INVALID,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub token_type: TokenType,
    pub content: String,
    pub is_ready: bool,
}

impl Token {
    pub fn new() -> Self {
        Token { token_type: TokenType::INVALID, content: String::new(), is_ready: false }
    }
    pub fn reset(&mut self) {
        self.token_type = TokenType::INVALID;
        self.content.clear();
        self.is_ready = false;
    }
}

impl Default for Token {
    fn default() -> Self { Token::new() }
}
