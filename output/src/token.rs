// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! Internal token representation used as contract between lexer and parser.
//!
//! Ported from `org.apache.commons.csv.Token`.

/// The type of a lexer token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// Token has no valid content, i.e. is in its initialized state.
    Invalid,
    /// Token with content, at beginning or in the middle of a line.
    Token,
    /// Token (which can have content) when the end of file is reached.
    Eof,
    /// Token with content when the end of a line is reached.
    EoRecord,
    /// Token is a comment line.
    Comment,
}

/// Internal token representation.
///
/// It is used as contract between the lexer and the parser.
#[derive(Debug)]
pub struct Token {
    /// Token type.
    pub token_type: TokenType,
    /// The content buffer.
    pub content: String,
    /// Token ready flag: indicates a valid token with content (ready for the parser).
    pub is_ready: bool,
}

impl Token {
    /// Creates a new invalid token.
    pub fn new() -> Self {
        Token {
            token_type: TokenType::Invalid,
            content: String::with_capacity(50),
            is_ready: false,
        }
    }

    /// Resets this token to the invalid state.
    pub fn reset(&mut self) {
        self.content.clear();
        self.token_type = TokenType::Invalid;
        self.is_ready = false;
    }
}

impl Default for Token {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} [{}]", self.token_type, self.content)
    }
}
