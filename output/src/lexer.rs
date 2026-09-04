// Port of Lexer.java
use crate::constants::{BACKSPACE, CR, CRLF, END_OF_STREAM, FF, LF, TAB, UNDEFINED};
use crate::error::CsvError;
use crate::format::CSVFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};

/// Sentinel char used to disable quote/escape/comment features.
const DISABLED: char = '\u{fffe}';

fn map_null_to_disabled(c: Option<char>) -> char {
    c.unwrap_or(DISABLED)
}

pub struct Lexer {
    delimiter: char,
    escape: char,
    quote_char: char,
    comment_start: char,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    reader: ExtendedBufferedReader,
    first_eol: Option<String>,
}

impl Lexer {
    pub fn new(format: CSVFormat, reader: ExtendedBufferedReader) -> Self {
        Lexer {
            reader,
            delimiter: format.get_delimiter(),
            escape: map_null_to_disabled(format.get_escape_character()),
            quote_char: map_null_to_disabled(format.get_quote_character()),
            comment_start: map_null_to_disabled(format.get_comment_marker()),
            ignore_surrounding_spaces: format.get_ignore_surrounding_spaces(),
            ignore_empty_lines: format.get_ignore_empty_lines(),
            first_eol: None,
        }
    }

    pub fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    pub fn next_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let mut last_char = self.reader.get_last_char();
        let mut c = self.reader.read().map_err(|e| CsvError::Io(e.to_string()))?;
        let mut eol = self.read_end_of_line(c)?;

        // Empty line detection
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read().map_err(|e| CsvError::Io(e.to_string()))?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = TokenType::EOF;
                    return Ok(());
                }
            }
        }

        // EOF detection
        if self.is_end_of_file(last_char) || (!self.is_delimiter(last_char) && self.is_end_of_file(c)) {
            token.token_type = TokenType::EOF;
            return Ok(());
        }

        // Comment detection
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line().map_err(|e| CsvError::Io(e.to_string()))?;
            match line {
                None => {
                    token.token_type = TokenType::EOF;
                    return Ok(());
                }
                Some(l) => {
                    let comment = l.trim().to_string();
                    token.content.push_str(&comment);
                    token.token_type = TokenType::COMMENT;
                    return Ok(());
                }
            }
        }

        // Main tokenization loop
        while token.token_type == TokenType::INVALID {
            if self.ignore_surrounding_spaces {
                while self.is_whitespace(c) && !eol {
                    c = self.reader.read().map_err(|e| CsvError::Io(e.to_string()))?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if self.is_delimiter(c) {
                token.token_type = TokenType::TOKEN;
            } else if eol {
                token.token_type = TokenType::EORECORD;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token)?;
            } else if self.is_end_of_file(c) {
                token.token_type = TokenType::EOF;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
            }
        }
        Ok(())
    }

    fn parse_simple_token(&mut self, token: &mut Token, mut ch: i32) -> Result<(), CsvError> {
        loop {
            if self.read_end_of_line(ch)? {
                token.token_type = TokenType::EORECORD;
                break;
            } else if self.is_end_of_file(ch) {
                token.token_type = TokenType::EOF;
                token.is_ready = true;
                break;
            } else if self.is_delimiter(ch) {
                token.token_type = TokenType::TOKEN;
                break;
            } else if self.is_escape(ch) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    // unexpected char after escape: append escape char + following char
                    let last = self.reader.get_last_char();
                    token.content.push(ch as u8 as char);
                    token.content.push(char::from_u32(last as u32).unwrap_or('\0'));
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap_or('\0'));
                }
                ch = self.reader.read().map_err(|e| CsvError::Io(e.to_string()))?;
            } else {
                token.content.push(char::from_u32(ch as u32).unwrap_or('\0'));
                ch = self.reader.read().map_err(|e| CsvError::Io(e.to_string()))?;
            }
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }

        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let start_line = self.get_current_line_number();
        loop {
            let c = self.reader.read().map_err(|e| CsvError::Io(e.to_string()))?;

            if self.is_escape(c) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    let last = self.reader.get_last_char();
                    token.content.push(char::from_u32(c as u32).unwrap_or('\0'));
                    token.content.push(char::from_u32(last as u32).unwrap_or('\0'));
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap_or('\0'));
                }
            } else if self.is_quote_char(c) {
                let next = self.reader.look_ahead().map_err(|e| CsvError::Io(e.to_string()))?;
                if self.is_quote_char(next) {
                    // doubled quote -> single quote in content
                    let c2 = self.reader.read().map_err(|e| CsvError::Io(e.to_string()))?;
                    token.content.push(char::from_u32(c2 as u32).unwrap_or('\0'));
                } else {
                    // closing quote: skip whitespace until delimiter/EOL/EOF
                    loop {
                        let c2 = self.reader.read().map_err(|e| CsvError::Io(e.to_string()))?;
                        if self.is_delimiter(c2) {
                            token.token_type = TokenType::TOKEN;
                            return Ok(());
                        } else if self.is_end_of_file(c2) {
                            token.token_type = TokenType::EOF;
                            token.is_ready = true;
                            return Ok(());
                        } else if self.read_end_of_line(c2)? {
                            token.token_type = TokenType::EORECORD;
                            return Ok(());
                        } else if !self.is_whitespace(c2) {
                            return Err(CsvError::Io(format!(
                                "(line {}) invalid char between encapsulated token and delimiter",
                                self.get_current_line_number()
                            )));
                        }
                    }
                }
            } else if self.is_end_of_file(c) {
                return Err(CsvError::Io(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line
                )));
            } else {
                token.content.push(char::from_u32(c as u32).unwrap_or('\0'));
            }
        }
    }

    /// Handle an escape sequence. The escape char has just been read.
    /// Returns the unescaped char or END_OF_STREAM if not a recognized escape.
    fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read().map_err(|e| CsvError::Io(e.to_string()))?;
        match ch {
            x if x == 'r' as i32 => Ok(CR as i32),
            x if x == 'n' as i32 => Ok(LF as i32),
            x if x == 't' as i32 => Ok(TAB as i32),
            x if x == 'b' as i32 => Ok(BACKSPACE as i32),
            x if x == 'f' as i32 => Ok(FF as i32),
            x if x == CR as i32 => Ok(x),
            x if x == LF as i32 => Ok(x),
            x if x == FF as i32 => Ok(x),
            x if x == TAB as i32 => Ok(x),
            x if x == BACKSPACE as i32 => Ok(x),
            x if x == END_OF_STREAM => Err(CsvError::Io("EOF whilst processing escape sequence".to_string())),
            x => {
                if self.is_meta_char(x) {
                    Ok(x)
                } else {
                    Ok(END_OF_STREAM)
                }
            }
        }
    }

    /// Greedily reads \n, \r, or \r\n. Returns true if ch is EOL.
    /// Updates first_eol on first encounter.
    fn read_end_of_line(&mut self, mut ch: i32) -> Result<bool, CsvError> {
        if ch == CR as i32 {
            let next = self.reader.look_ahead().map_err(|e| CsvError::Io(e.to_string()))?;
            if next == LF as i32 {
                ch = self.reader.read().map_err(|e| CsvError::Io(e.to_string()))?;
                let _ = ch;
                if self.first_eol.is_none() {
                    self.first_eol = Some(CRLF.to_string());
                }
            } else if self.first_eol.is_none() {
                self.first_eol = Some("\r".to_string());
            }
            return Ok(true);
        }
        if ch == LF as i32 {
            if self.first_eol.is_none() {
                self.first_eol = Some("\n".to_string());
            }
            return Ok(true);
        }
        Ok(false)
    }

    pub fn get_current_line_number(&self) -> i64 {
        self.reader.get_current_line_number()
    }

    pub fn get_character_position(&self) -> i64 {
        self.reader.get_position()
    }

    pub fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    pub fn close(&mut self) {
        self.reader.close();
    }

    fn is_whitespace(&self, ch: i32) -> bool {
        !self.is_delimiter(ch) && ch >= 0 && char::from_u32(ch as u32).map_or(false, |c| c.is_whitespace())
    }

    fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    fn is_end_of_file(&self, ch: i32) -> bool {
        ch == END_OF_STREAM
    }

    fn is_delimiter(&self, ch: i32) -> bool {
        ch == self.delimiter as i32
    }

    fn is_escape(&self, ch: i32) -> bool {
        self.escape != DISABLED && ch == self.escape as i32
    }

    fn is_quote_char(&self, ch: i32) -> bool {
        self.quote_char != DISABLED && ch == self.quote_char as i32
    }

    fn is_comment_start(&self, ch: i32) -> bool {
        self.comment_start != DISABLED && ch == self.comment_start as i32
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.delimiter as i32
            || (self.escape != DISABLED && ch == self.escape as i32)
            || (self.quote_char != DISABLED && ch == self.quote_char as i32)
            || (self.comment_start != DISABLED && ch == self.comment_start as i32)
    }
}

fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end_matches(|c: char| c.is_whitespace()).len();
    s.truncate(trimmed_len);
}

/// Public token descriptor for the probe CLI.
#[derive(Debug, Clone)]
pub struct TokenInfo {
    pub token_type: String,
    pub content: String,
    pub is_ready: bool,
}

/// Tokenize input string using the given format, returning all tokens up to and including EOF.
pub fn tokenize(input: &str, format: CSVFormat) -> Result<Vec<TokenInfo>, CsvError> {
    use crate::reader::ExtendedBufferedReader;
    use crate::token::{Token, TokenType};
    use std::io::Cursor;

    let cursor = Cursor::new(input.to_owned().into_bytes());
    let ebr = ExtendedBufferedReader::new(cursor);
    let mut lexer = Lexer::new(format, ebr);
    let mut tokens = Vec::new();
    loop {
        let mut tok = Token::new();
        lexer.next_token(&mut tok)?;
        let type_str = match tok.token_type {
            TokenType::TOKEN => "TOKEN",
            TokenType::EORECORD => "EORECORD",
            TokenType::EOF => "EOF",
            TokenType::COMMENT => "COMMENT",
            TokenType::INVALID => "INVALID",
        };
        let is_eof = tok.token_type == TokenType::EOF;
        tokens.push(TokenInfo {
            token_type: type_str.to_string(),
            content: tok.content.clone(),
            is_ready: tok.is_ready,
        });
        if is_eof {
            break;
        }
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CSVFormat;
    use crate::reader::ExtendedBufferedReader;
    use crate::token::{Token, TokenType};

    fn tokenize_all(format: CSVFormat, input: &str) -> Result<Vec<(TokenType, String, bool)>, CsvError> {
        let reader = ExtendedBufferedReader::new(std::io::Cursor::new(input.to_string()));
        let mut lexer = Lexer::new(format, reader);
        let mut results = Vec::new();
        loop {
            let mut token = Token::new();
            lexer.next_token(&mut token)?;
            let tt = token.token_type;
            let content = token.content.clone();
            let ready = token.is_ready;
            results.push((tt, content, ready));
            if tt == TokenType::EOF {
                break;
            }
        }
        Ok(results)
    }

    fn default_format() -> CSVFormat {
        CSVFormat::default_format()
    }

    #[test]
    fn test_simple_tokens() {
        // golden: "a,b,c" -> TOKEN(a,false), TOKEN(b,false), EOF(c,true)
        let tokens = tokenize_all(default_format(), "a,b,c").unwrap();
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0], (TokenType::TOKEN, "a".into(), false));
        assert_eq!(tokens[1], (TokenType::TOKEN, "b".into(), false));
        assert_eq!(tokens[2], (TokenType::EOF, "c".into(), true));
    }

    #[test]
    fn test_crlf() {
        // golden: "a,b\r\nc,d"
        let tokens = tokenize_all(default_format(), "a,b\r\nc,d").unwrap();
        assert_eq!(tokens.len(), 4);
        assert_eq!(tokens[0], (TokenType::TOKEN, "a".into(), false));
        assert_eq!(tokens[1], (TokenType::EORECORD, "b".into(), false));
        assert_eq!(tokens[2], (TokenType::TOKEN, "c".into(), false));
        assert_eq!(tokens[3], (TokenType::EOF, "d".into(), true));
    }

    #[test]
    fn test_lf() {
        // golden: "a,b\nc,d"
        let tokens = tokenize_all(default_format(), "a,b\nc,d").unwrap();
        assert_eq!(tokens.len(), 4);
        assert_eq!(tokens[0], (TokenType::TOKEN, "a".into(), false));
        assert_eq!(tokens[1], (TokenType::EORECORD, "b".into(), false));
        assert_eq!(tokens[2], (TokenType::TOKEN, "c".into(), false));
        assert_eq!(tokens[3], (TokenType::EOF, "d".into(), true));
    }

    #[test]
    fn test_cr_only() {
        // golden: "a,b\rc,d"
        let tokens = tokenize_all(default_format(), "a,b\rc,d").unwrap();
        assert_eq!(tokens.len(), 4);
        assert_eq!(tokens[0], (TokenType::TOKEN, "a".into(), false));
        assert_eq!(tokens[1], (TokenType::EORECORD, "b".into(), false));
        assert_eq!(tokens[2], (TokenType::TOKEN, "c".into(), false));
        assert_eq!(tokens[3], (TokenType::EOF, "d".into(), true));
    }

    #[test]
    fn test_quoted_token() {
        // golden: "\"hello world\",b"
        let tokens = tokenize_all(default_format(), "\"hello world\",b").unwrap();
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0], (TokenType::TOKEN, "hello world".into(), false));
        assert_eq!(tokens[1], (TokenType::EOF, "b".into(), true));
    }

    #[test]
    fn test_doubled_quote() {
        // golden: "\"say \"\"hi\"\"\",b" -> TOKEN(say "hi"), EOF(b)
        let tokens = tokenize_all(default_format(), "\"say \"\"hi\"\"\",b").unwrap();
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0], (TokenType::TOKEN, "say \"hi\"".into(), false));
        assert_eq!(tokens[1], (TokenType::EOF, "b".into(), true));
    }

    #[test]
    fn test_empty_input() {
        // golden: "" -> EOF("", not ready)
        let tokens = tokenize_all(default_format(), "").unwrap();
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0], (TokenType::EOF, "".into(), false));
    }

    #[test]
    fn test_trailing_delimiter() {
        // golden: ",," -> TOKEN(""), TOKEN(""), EOF("", ready)
        let tokens = tokenize_all(default_format(), ",,").unwrap();
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0], (TokenType::TOKEN, "".into(), false));
        assert_eq!(tokens[1], (TokenType::TOKEN, "".into(), false));
        assert_eq!(tokens[2], (TokenType::EOF, "".into(), true));
    }

    #[test]
    fn test_quoted_delimiter_inside() {
        // golden: "\"a,b\",\"c,d\""
        let tokens = tokenize_all(default_format(), "\"a,b\",\"c,d\"").unwrap();
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0], (TokenType::TOKEN, "a,b".into(), false));
        assert_eq!(tokens[1], (TokenType::EOF, "c,d".into(), true));
    }

    #[test]
    fn test_quoted_crlf_inside() {
        // golden: "\"a\r\nb\",c"
        let tokens = tokenize_all(default_format(), "\"a\r\nb\",c").unwrap();
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0], (TokenType::TOKEN, "a\r\nb".into(), false));
        assert_eq!(tokens[1], (TokenType::EOF, "c".into(), true));
    }

    #[test]
    fn test_surrounding_spaces() {
        // golden: " a , b , c " with ignore_surrounding_spaces + ignore_empty_lines
        let format = CSVFormat::new_format(',').unwrap()
            .with_ignore_surrounding_spaces(true).unwrap()
            .with_ignore_empty_lines(true).unwrap();
        let tokens = tokenize_all(format, " a , b , c ").unwrap();
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0], (TokenType::TOKEN, "a".into(), false));
        assert_eq!(tokens[1], (TokenType::TOKEN, "b".into(), false));
        assert_eq!(tokens[2], (TokenType::EOF, "c".into(), true));
    }

    #[test]
    fn test_comment() {
        // golden: "# this is a comment\na,b" with comment='#', ignore_empty_lines
        let format = CSVFormat::new_format(',').unwrap()
            .with_comment_marker(Some('#')).unwrap()
            .with_ignore_empty_lines(true).unwrap();
        let tokens = tokenize_all(format, "# this is a comment\na,b").unwrap();
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0], (TokenType::COMMENT, "this is a comment".into(), false));
        assert_eq!(tokens[1], (TokenType::TOKEN, "a".into(), false));
        assert_eq!(tokens[2], (TokenType::EOF, "b".into(), true));
    }

    #[test]
    fn test_eof_in_quote_error() {
        // golden: "\"unclosed" -> error message exact text
        let err = tokenize_all(default_format(), "\"unclosed").unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("(startline 1) EOF reached before encapsulated token finished"),
            "unexpected error: {}",
            msg
        );
    }

    #[test]
    fn test_invalid_char_after_quote_error() {
        // non-whitespace/non-delimiter char after closing quote
        let err = tokenize_all(default_format(), "\"hello\"x,b").unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("invalid char between encapsulated token and delimiter"),
            "unexpected error: {}",
            msg
        );
    }

    #[test]
    fn test_tdf_format() {
        // golden: TDF "a\tb\tc"
        let tokens = tokenize_all(CSVFormat::tdf(), "a\tb\tc").unwrap();
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0], (TokenType::TOKEN, "a".into(), false));
        assert_eq!(tokens[1], (TokenType::TOKEN, "b".into(), false));
        assert_eq!(tokens[2], (TokenType::EOF, "c".into(), true));
    }

    #[test]
    fn test_trailing_crlf() {
        // golden: "a,b\r\nc,d\r\n"
        let tokens = tokenize_all(default_format(), "a,b\r\nc,d\r\n").unwrap();
        assert_eq!(tokens.len(), 5);
        assert_eq!(tokens[0], (TokenType::TOKEN, "a".into(), false));
        assert_eq!(tokens[1], (TokenType::EORECORD, "b".into(), false));
        assert_eq!(tokens[2], (TokenType::TOKEN, "c".into(), false));
        assert_eq!(tokens[3], (TokenType::EORECORD, "d".into(), false));
        assert_eq!(tokens[4], (TokenType::EOF, "".into(), false));
    }

    #[test]
    fn test_empty_quoted() {
        // golden: "\"\"" -> EOF("", ready=true)
        let tokens = tokenize_all(default_format(), "\"\"").unwrap();
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0], (TokenType::EOF, "".into(), true));
    }

    #[test]
    fn test_informix_backslash_escape() {
        // golden: InformixUnload "a\\|b|c" -> TOKEN("a|b"), EOF("c",ready)
        let tokens = tokenize_all(CSVFormat::informix_unload(), "a\\|b|c").unwrap();
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0], (TokenType::TOKEN, "a|b".into(), false));
        assert_eq!(tokens[1], (TokenType::EOF, "c".into(), true));
    }

    #[test]
    fn test_quoted_embedded_newline_tab() {
        // golden: "\"line1\nline2\ttab\",\"normal\""
        let tokens = tokenize_all(default_format(), "\"line1\nline2\ttab\",\"normal\"").unwrap();
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0], (TokenType::TOKEN, "line1\nline2\ttab".into(), false));
        assert_eq!(tokens[1], (TokenType::EOF, "normal".into(), true));
    }

    #[test]
    fn test_first_eol_crlf() {
        let reader = ExtendedBufferedReader::new(std::io::Cursor::new("a\r\nb"));
        let mut lexer = Lexer::new(default_format(), reader);
        let mut token = Token::new();
        lexer.next_token(&mut token).unwrap();
        assert_eq!(lexer.get_first_eol(), Some("\r\n"));
    }

    #[test]
    fn test_first_eol_lf() {
        let reader = ExtendedBufferedReader::new(std::io::Cursor::new("a\nb"));
        let mut lexer = Lexer::new(default_format(), reader);
        let mut token = Token::new();
        lexer.next_token(&mut token).unwrap();
        assert_eq!(lexer.get_first_eol(), Some("\n"));
    }

    #[test]
    fn test_first_eol_cr() {
        let reader = ExtendedBufferedReader::new(std::io::Cursor::new("a\rb"));
        let mut lexer = Lexer::new(default_format(), reader);
        let mut token = Token::new();
        lexer.next_token(&mut token).unwrap();
        assert_eq!(lexer.get_first_eol(), Some("\r"));
    }

    #[test]
    fn test_reader_read_line_no_position_update() {
        // Parity fix: read_line must NOT update position
        use crate::reader::ExtendedBufferedReader;
        let mut reader = ExtendedBufferedReader::new(std::io::Cursor::new("# comment\na,b"));
        let c = reader.read().unwrap();
        assert_eq!(c, '#' as i32);
        let pos_before = reader.get_position();
        assert_eq!(pos_before, 1);
        let line = reader.read_line().unwrap();
        assert_eq!(line.unwrap(), " comment");
        assert_eq!(
            reader.get_position(),
            pos_before,
            "read_line() must not update position (Java BufferedReader.readLine parity)"
        );
        assert_eq!(reader.get_last_char(), LF as i32);
    }

    #[test]
    fn test_mysql_backslash_escape() {
        // MySQL: escape='\', delimiter=','
        // "a\,b,c": '\' followed by ',' - ',' is meta (delimiter) -> returns ','
        // token = "a,b" TOKEN, then "c" EOF
        // But let's verify actual behavior with the golden fixture
        // golden says: "a\\,b,c" (actual: "a\,b,c") -> EOF content "a\\,b,c"
        // This suggests MySQL may handle this differently - let's test actual behavior
        // MySQL predefined format: escape='\', delimiter=','
        // golden fixture entry #6: input "a\,b,c" -> single EOF token content="a\,b,c", is_ready=true
        // With MySQL escape, '\,' -> ',' (literal comma), so the whole input is one token
        let tokens = tokenize_all(CSVFormat::mysql(), "a\\,b,c").unwrap();
        assert_eq!(tokens, vec![(TokenType::EOF, "a\\,b,c".into(), true)]);
    }

    #[test]
    fn test_ignore_empty_lines() {
        // Empty lines should be skipped when ignore_empty_lines=true
        // input="\n\na,b\n\nc,d": leading empty lines skipped, then a,b record, empty line skipped, c,d record
        let format = CSVFormat::new_format(',').unwrap()
            .with_ignore_empty_lines(true).unwrap();
        let tokens = tokenize_all(format, "\n\na,b\n\nc,d").unwrap();
        // Expected: TOKEN("a"), EORECORD("b"), TOKEN("c"), EOF("d", true)
        assert_eq!(tokens, vec![
            (TokenType::TOKEN, "a".into(), false),
            (TokenType::EORECORD, "b".into(), false),
            (TokenType::TOKEN, "c".into(), false),
            (TokenType::EOF, "d".into(), true),
        ]);
    }
}
