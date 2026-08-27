use std::io::Read;
use crate::constants::{UNDEFINED, CR, LF};
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::reader::{ExtendedBufferedReader, EOF};
use crate::token::{Token, TokenType};

/// Tokenizer for CSV input — analog of Java's Lexer.
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    /// Delimiter as a char slice.
    delimiter: Vec<char>,
    /// Escape character, or UNDEFINED if none.
    escape: i32,
    /// Quote character, or UNDEFINED if none.
    quote_char: i32,
    /// Comment start character, or UNDEFINED if none.
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
    /// Buffer for multi-char delimiter peek (delimiter.len()-1 slots).
    delimiter_buf: Vec<char>,
    /// Buffer for escape-delimiter peek (2*delimiter.len()-1 slots).
    escape_delimiter_buf: Vec<char>,
    /// Whether the last consumed delimiter caused the token-type to be TOKEN.
    is_last_token_delimiter: bool,
    /// The first EOL sequence seen (for output normalization).
    first_eol: Option<String>,
}

impl<R: Read> Lexer<R> {
    /// Creates a new Lexer from a format and a reader.
    pub fn new(format: CsvFormat, reader: ExtendedBufferedReader<R>) -> Self {
        let delimiter: Vec<char> = format.get_delimiter().chars().collect();
        let escape = null_to_disabled(format.get_escape_character());
        let quote_char = null_to_disabled(format.get_quote_character());
        let comment_start = null_to_disabled(format.get_comment_marker());
        let dl = delimiter.len();
        let delimiter_buf = vec!['\0'; if dl > 1 { dl - 1 } else { 0 }];
        let escape_delimiter_buf = vec!['\0'; if dl > 0 { 2 * dl - 1 } else { 0 }];
        Lexer {
            reader,
            ignore_surrounding_spaces: format.get_ignore_surrounding_spaces(),
            ignore_empty_lines: format.get_ignore_empty_lines(),
            lenient_eof: format.get_lenient_eof(),
            trailing_data: format.get_trailing_data(),
            delimiter,
            escape,
            quote_char,
            comment_start,
            delimiter_buf,
            escape_delimiter_buf,
            is_last_token_delimiter: false,
            first_eol: None,
        }
    }

    // ------------------------------------------------------------------
    // Accessors
    // ------------------------------------------------------------------

    pub fn get_current_line_number(&self) -> u64 {
        self.reader.get_line_number()
    }

    pub fn get_character_position(&self) -> u64 {
        self.reader.get_position()
    }

    pub fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    pub fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    // ------------------------------------------------------------------
    // Character classification
    // ------------------------------------------------------------------

    fn is_end_of_file(&self, ch: i32) -> bool {
        ch == EOF
    }

    fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    // ------------------------------------------------------------------
    // Delimiter detection
    // ------------------------------------------------------------------

    /// Tests whether `ch` starts a delimiter sequence.
    /// For multi-char delimiters, also consumes the remaining delimiter chars.
    fn is_delimiter(&mut self, ch: i32) -> Result<bool, CsvError> {
        self.is_last_token_delimiter = false;
        if self.delimiter.is_empty() || ch != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Peek at remaining delimiter chars
        let buf = &mut self.delimiter_buf;
        for slot in buf.iter_mut() { *slot = '\0'; }
        self.reader.peek_buf(buf)?;
        for i in 0..buf.len() {
            if buf[i] != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        // Consume the remaining delimiter chars
        let count = self.reader.read_into(&mut self.delimiter_buf.clone())?;
        self.is_last_token_delimiter = count != EOF;
        Ok(self.is_last_token_delimiter)
    }

    /// Tests if the next characters form an escape-delimiter sequence.
    /// For delimiter "[|]" and escape '!': matches "![!|!]".
    fn is_escape_delimiter(&mut self) -> Result<bool, CsvError> {
        let dl = self.delimiter.len();
        if dl == 0 { return Ok(false); }
        let buf = &mut self.escape_delimiter_buf;
        for slot in buf.iter_mut() { *slot = '\0'; }
        self.reader.peek_buf(buf)?;
        if buf[0] != self.delimiter[0] {
            return Ok(false);
        }
        for i in 1..dl {
            if buf[2 * i] != self.delimiter[i] || buf[2 * i - 1] as i32 != self.escape {
                return Ok(false);
            }
        }
        let count = self.reader.read_into(&mut self.escape_delimiter_buf.clone())?;
        Ok(count != EOF)
    }

    // ------------------------------------------------------------------
    // EOL detection
    // ------------------------------------------------------------------

    /// Greedily consumes CR/LF/CRLF and returns true if an EOL was seen.
    /// Also records the first EOL sequence.
    fn read_end_of_line(&mut self, ch: i32) -> Result<bool, CsvError> {
        let mut cur = ch;
        if cur == CR as i32 && self.reader.peek()? == LF as i32 {
            cur = self.reader.read_char()?;
            if self.first_eol.is_none() {
                self.first_eol = Some("\r\n".to_string());
            }
        }
        if self.first_eol.is_none() {
            if cur == LF as i32 {
                self.first_eol = Some("\n".to_string());
            } else if cur == CR as i32 {
                self.first_eol = Some("\r".to_string());
            }
        }
        Ok(cur == LF as i32 || cur == CR as i32)
    }

    // ------------------------------------------------------------------
    // Escape handling
    // ------------------------------------------------------------------

    /// Reads the character following the escape character and returns the
    /// unescaped value, or EOF if the char is not a valid escape target.
    fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read_char()?;
        match ch {
            x if x == 'r' as i32 => Ok(CR as i32),
            x if x == 'n' as i32 => Ok(LF as i32),
            x if x == 't' as i32 => Ok('\t' as i32),
            x if x == 'b' as i32 => Ok('\x08' as i32),
            x if x == 'f' as i32 => Ok('\x0C' as i32),
            x if x == CR as i32 => Ok(CR as i32),
            x if x == LF as i32 => Ok(LF as i32),
            x if x == '\x0C' as i32 => Ok(x),
            x if x == '\t' as i32 => Ok(x),
            x if x == '\x08' as i32 => Ok(x),
            x if x == EOF => Err(CsvError::Parse("EOF while processing escape sequence".to_string())),
            x => {
                if self.is_meta_char(x) {
                    Ok(x)
                } else {
                    Ok(EOF) // unexpected — caller appends escape + lastChar
                }
            }
        }
    }

    /// Appends the next escaped character to the token's content.
    fn append_next_escaped_character(&mut self, token: &mut Token) -> Result<(), CsvError> {
        if self.is_escape_delimiter()? {
            let delim: String = self.delimiter.iter().collect();
            token.content.push_str(&delim);
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                // unexpected char after escape
                let esc = char::from_u32(self.escape as u32).unwrap_or('\\');
                let last = char::from_u32(self.reader.get_last_char() as u32).unwrap_or('\0');
                token.content.push(esc);
                token.content.push(last);
            } else {
                let ch = char::from_u32(unescaped as u32).unwrap_or('\u{FFFD}');
                token.content.push(ch);
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // Trimming
    // ------------------------------------------------------------------

    fn trim_trailing_spaces(s: &mut String) {
        let trimmed_len = s.trim_end_matches(|c: char| c.is_whitespace()).len();
        s.truncate(trimmed_len);
    }

    // ------------------------------------------------------------------
    // Token parsing
    // ------------------------------------------------------------------

    /// Parses a quoted (encapsulated) token.
    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        token.is_quoted = true;
        let start_line = self.get_current_line_number();
        loop {
            let c = self.reader.read_char()?;
            if self.is_quote_char(c) {
                let next_peek = self.reader.peek()?;
                if self.is_quote_char(next_peek) {
                    // Doubled quote — add single quote to content
                    let ch = self.reader.read_char()?;
                    let q = char::from_u32(ch as u32).unwrap_or('"');
                    token.content.push(q);
                } else {
                    // Closing quote — skip whitespace until delimiter/EOL/EOF
                    loop {
                        let c2 = self.reader.read_char()?;
                        if self.is_delimiter(c2)? {
                            token.token_type = TokenType::Token;
                            return Ok(());
                        }
                        if self.is_end_of_file(c2) {
                            token.token_type = TokenType::Eof;
                            token.is_ready = true;
                            return Ok(());
                        }
                        if self.read_end_of_line(c2)? {
                            token.token_type = TokenType::EoRecord;
                            return Ok(());
                        }
                        if self.trailing_data {
                            let ch = char::from_u32(c2 as u32).unwrap_or('\u{FFFD}');
                            token.content.push(ch);
                        } else if !char::from_u32(c2 as u32).map(|c| c.is_whitespace()).unwrap_or(false) {
                            return Err(CsvError::Parse(format!(
                                "Invalid character between encapsulated token and delimiter at line: {}, position: {}",
                                self.get_current_line_number(), self.get_character_position()
                            )));
                        }
                    }
                }
            } else if self.is_escape(c) {
                self.append_next_escaped_character(token)?;
            } else if self.is_end_of_file(c) {
                if self.lenient_eof {
                    token.token_type = TokenType::Eof;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(CsvError::Parse(format!(
                    "(startline {}) EOF reached before encapsulated token finished", start_line
                )));
            } else {
                let ch = char::from_u32(c as u32).unwrap_or('\u{FFFD}');
                token.content.push(ch);
            }
        }
    }

    /// Parses a simple (unquoted) token.
    fn parse_simple_token(&mut self, token: &mut Token, first_ch: i32) -> Result<(), CsvError> {
        // Reserve capacity hint
        token.content.reserve(32);
        let mut cur = first_ch;
        loop {
            if self.read_end_of_line(cur)? {
                token.token_type = TokenType::EoRecord;
                break;
            }
            if self.is_end_of_file(cur) {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
                break;
            }
            if self.is_delimiter(cur)? {
                token.token_type = TokenType::Token;
                break;
            }
            if self.is_escape(cur) {
                self.append_next_escaped_character(token)?;
            } else {
                let ch = char::from_u32(cur as u32).unwrap_or('\u{FFFD}');
                token.content.push(ch);
            }
            cur = self.reader.read_char()?;
        }
        if self.ignore_surrounding_spaces {
            Self::trim_trailing_spaces(&mut token.content);
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // Main entry point
    // ------------------------------------------------------------------

    /// Reads the next token into `token` (caller must have reset it).
    /// Returns a reference to the token.
    pub fn next_token<'a>(&mut self, token: &'a mut Token) -> Result<&'a Token, CsvError> {
        let mut last_char = self.reader.get_last_char();
        let mut c = self.reader.read_char()?;
        let mut eol = self.read_end_of_line(c)?;

        // Skip empty lines if configured
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read_char()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = TokenType::Eof;
                    return Ok(token);
                }
            }
        }

        // Check for EOF condition
        if self.is_end_of_file(last_char)
            || (!self.is_last_token_delimiter && self.is_end_of_file(c))
        {
            token.token_type = TokenType::Eof;
            return Ok(token);
        }

        // Comment detection
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line()?;
            match line {
                None => {
                    token.token_type = TokenType::Eof;
                }
                Some(s) => {
                    token.content.reserve(s.len());
                    let comment = s.trim().to_string();
                    token.content.push_str(&comment);
                    token.token_type = TokenType::Comment;
                }
            }
            return Ok(token);
        }

        // Main tokenization loop
        while token.token_type == TokenType::Invalid {
            let mut delimiter_found = false;

            // Skip leading whitespace if ignoreSurroundingSpaces
            if self.ignore_surrounding_spaces {
                while char::from_u32(c as u32).map(|ch| ch.is_whitespace()).unwrap_or(false) && !eol {
                    if self.is_delimiter(c)? {
                        delimiter_found = true;
                        break;
                    }
                    c = self.reader.read_char()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if delimiter_found || self.is_delimiter(c)? {
                token.token_type = TokenType::Token;
            } else if eol {
                token.token_type = TokenType::EoRecord;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token)?;
            } else if self.is_end_of_file(c) {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
            }
        }

        Ok(token)
    }
}

// -------------------------------------------------------------------------
// Helper
// -------------------------------------------------------------------------

fn null_to_disabled(ch: Option<char>) -> i32 {
    match ch {
        None => UNDEFINED,
        Some(c) => c as i32,
    }
}

// -------------------------------------------------------------------------
// Unit tests
// -------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CsvFormatBuilder;
    use crate::token::TokenType;

    fn make_lexer(input: &'static str) -> Lexer<&'static [u8]> {
        let fmt = CsvFormatBuilder::default().build();
        let reader = ExtendedBufferedReader::new(input.as_bytes());
        Lexer::new(fmt, reader)
    }

    fn make_lexer_fmt(input: &'static str, fmt: CsvFormat) -> Lexer<&'static [u8]> {
        let reader = ExtendedBufferedReader::new(input.as_bytes());
        Lexer::new(fmt, reader)
    }

    fn next(lexer: &mut Lexer<&'static [u8]>) -> Token {
        let mut t = Token::new();
        lexer.next_token(&mut t).unwrap();
        t
    }

    #[test]
    fn test_simple_tokens() {
        let mut l = make_lexer("a,b,c");
        let t = next(&mut l);
        assert_eq!(t.token_type, TokenType::Token);
        assert_eq!(t.content, "a");
        let t = next(&mut l);
        assert_eq!(t.token_type, TokenType::Token);
        assert_eq!(t.content, "b");
        let t = next(&mut l);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "c");
    }

    #[test]
    fn test_empty_field() {
        let mut l = make_lexer(",");
        let t = next(&mut l);
        assert_eq!(t.token_type, TokenType::Token);
        assert_eq!(t.content, "");
        let t = next(&mut l);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "");
    }

    #[test]
    fn test_eol_lf() {
        let mut l = make_lexer("a,b\nc,d");
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::EoRecord);
        assert_eq!(t2.content, "b");
        let t3 = next(&mut l);
        assert_eq!(t3.token_type, TokenType::Token);
        assert_eq!(t3.content, "c");
        let t4 = next(&mut l);
        assert_eq!(t4.token_type, TokenType::Eof);
        assert_eq!(t4.content, "d");
    }

    #[test]
    fn test_eol_crlf() {
        let mut l = make_lexer("a\r\nb");
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::EoRecord);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "b");
    }

    #[test]
    fn test_eol_cr() {
        let mut l = make_lexer("a\rb");
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::EoRecord);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "b");
    }

    #[test]
    fn test_quoted_simple() {
        let mut l = make_lexer("\"hello\"");
        let t = next(&mut l);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "hello");
        assert!(t.is_quoted);
    }

    #[test]
    fn test_quoted_with_embedded_delimiter() {
        let mut l = make_lexer("\"a,b\",c");
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a,b");
        assert!(t1.is_quoted);
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "c");
    }

    #[test]
    fn test_quoted_with_embedded_newline() {
        let mut l = make_lexer("\"a\nb\",c");
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a\nb");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "c");
    }

    #[test]
    fn test_doubled_quote_escape() {
        let mut l = make_lexer("\"a\"\"b\"");
        let t = next(&mut l);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "a\"b");
    }

    #[test]
    fn test_escape_character() {
        let fmt = CsvFormatBuilder::default()
            .set_escape_character(Some('\\'))
            .set_quote_character(None)
            .build();
        let mut l = make_lexer_fmt("a\\,b,c", fmt);
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a,b");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "c");
    }

    #[test]
    fn test_comment_line() {
        let fmt = CsvFormatBuilder::default()
            .set_comment_marker(Some('#'))
            .build();
        let mut l = make_lexer_fmt("# this is a comment\na,b", fmt);
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::Comment);
        assert_eq!(t1.content, "this is a comment");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Token);
        assert_eq!(t2.content, "a");
        let t3 = next(&mut l);
        assert_eq!(t3.token_type, TokenType::Eof);
        assert_eq!(t3.content, "b");
    }

    #[test]
    fn test_ignore_surrounding_spaces() {
        let fmt = CsvFormatBuilder::default()
            .set_ignore_surrounding_spaces(true)
            .build();
        let mut l = make_lexer_fmt("  a  ,  b  ", fmt);
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "b");
    }

    #[test]
    fn test_ignore_empty_lines() {
        // Default format has ignoreEmptyLines=true
        let mut l = make_lexer("a\n\nb");
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::EoRecord);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "b");
    }

    #[test]
    fn test_empty_input_gives_eof() {
        let mut l = make_lexer("");
        let t = next(&mut l);
        assert_eq!(t.token_type, TokenType::Eof);
    }

    #[test]
    fn test_tab_delimiter() {
        let fmt = CsvFormatBuilder::default()
            .set_delimiter("\t")
            .build();
        let mut l = make_lexer_fmt("a\tb\tc", fmt);
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Token);
        assert_eq!(t2.content, "b");
        let t3 = next(&mut l);
        assert_eq!(t3.token_type, TokenType::Eof);
        assert_eq!(t3.content, "c");
    }

    #[test]
    fn test_quoted_eorecord() {
        let mut l = make_lexer("\"a\"\n\"b\"");
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::EoRecord);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "b");
    }

    #[test]
    fn test_multi_char_delimiter() {
        let fmt = CsvFormatBuilder::default()
            .set_delimiter("::")
            .build();
        let mut l = make_lexer_fmt("a::b::c", fmt);
        let t1 = next(&mut l);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut l);
        assert_eq!(t2.token_type, TokenType::Token);
        assert_eq!(t2.content, "b");
        let t3 = next(&mut l);
        assert_eq!(t3.token_type, TokenType::Eof);
        assert_eq!(t3.content, "c");
    }

    #[test]
    fn test_token_content_capacity() {
        // Token starts with capacity 50 (from Token::new())
        let t = Token::new();
        assert!(t.content.capacity() >= 50);
    }

    #[test]
    fn test_lenient_eof_in_quoted() {
        let fmt = CsvFormatBuilder::default()
            .set_lenient_eof(true)
            .build();
        let mut l = make_lexer_fmt("\"unclosed", fmt);
        let t = next(&mut l);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "unclosed");
        assert!(t.is_ready);
    }

    #[test]
    fn test_escape_n_in_quoted() {
        let fmt = CsvFormatBuilder::default()
            .set_escape_character(Some('\\'))
            .build();
        let mut l = make_lexer_fmt("\"a\\nb\"", fmt);
        let t = next(&mut l);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "a\nb");
    }
}
