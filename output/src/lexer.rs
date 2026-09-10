use crate::constants::{BACKSPACE, CR, CRLF, END_OF_STREAM, FF, LF, TAB, UNDEFINED};
use crate::error::{CsvError, Result};
use crate::format::CSVFormat;
use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};
use std::io::Read;

/// Sentinel used to disable comment/escape/quote matching.
/// U+FFFE — won't collide with real input (would be surrogate-encoded in UTF-16).
const DISABLED: i32 = 0xFFFE;

/// CR/LF string constants for firstEol.
const CR_STRING: &str = "\r";
const LF_STRING: &str = "\n";

/// Mirrors org.apache.commons.csv.Lexer.
/// Operates on UTF-16 code units with i32 sentinels (-1=EOF, -2=UNDEFINED).
pub struct Lexer<R: Read> {
    pub(crate) reader: ExtendedBufferedReader<R>,
    delimiter: i32,
    escape: i32,
    quote_char: i32,
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    first_eol: Option<String>,
}

impl<R: Read> Lexer<R> {
    pub fn new(format: CSVFormat, reader: ExtendedBufferedReader<R>) -> Self {
        Lexer {
            reader,
            delimiter: format.delimiter as i32,
            escape: map_null_to_disabled(format.escape),
            quote_char: map_null_to_disabled(format.quote_char),
            comment_start: map_null_to_disabled(format.comment_marker),
            ignore_surrounding_spaces: format.ignore_surrounding_spaces,
            ignore_empty_lines: format.ignore_empty_lines,
            first_eol: None,
        }
    }

    /// Returns the first end-of-line sequence observed in the input.
    pub fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Parses the next token into `token`, returning a reference to it.
    pub fn next_token<'a>(&mut self, token: &'a mut Token) -> Result<&'a Token> {
        // get the last read char (required for empty line detection)
        let mut last_char = self.reader.get_last_char();

        // read the next char and set eol
        let mut c = self.reader.read().map_err(io_to_csv)?;
        let mut eol = self.read_end_of_line(c)?;

        // empty line detection: eol AND (last char was EOL or beginning)
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read().map_err(io_to_csv)?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = TokenType::Eof;
                    return Ok(token);
                }
            }
        }

        // did we reach eof during the last iteration already? EOF
        if self.is_end_of_file(last_char)
            || (!self.is_delimiter(last_char) && self.is_end_of_file(c))
        {
            token.token_type = TokenType::Eof;
            return Ok(token);
        }

        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line().map_err(io_to_csv)?;
            match line {
                None => {
                    token.token_type = TokenType::Eof;
                    return Ok(token);
                }
                Some(l) => {
                    let comment = l.trim().to_string();
                    token.content.push_str(&comment);
                    token.token_type = TokenType::Comment;
                    return Ok(token);
                }
            }
        }

        // important: make sure a new char gets consumed in each iteration
        while token.token_type == TokenType::Invalid {
            // ignore whitespaces at beginning of a token
            if self.ignore_surrounding_spaces {
                while self.is_whitespace(c) && !eol {
                    c = self.reader.read().map_err(io_to_csv)?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if self.is_delimiter(c) {
                // empty token return TOKEN("")
                token.token_type = TokenType::Token;
            } else if eol {
                // empty token return EORECORD("")
                token.token_type = TokenType::EoRecord;
            } else if self.is_quote_char(c) {
                // consume encapsulated token
                self.parse_encapsulated_token(token)?;
            } else if self.is_end_of_file(c) {
                // end of file return EOF()
                token.token_type = TokenType::Eof;
                token.is_ready = true; // there is data at EOF
            } else {
                // next token must be a simple token
                self.parse_simple_token(token, c)?;
            }
        }
        Ok(token)
    }

    fn parse_simple_token(&mut self, token: &mut Token, mut ch: i32) -> Result<()> {
        loop {
            if self.read_end_of_line(ch)? {
                token.token_type = TokenType::EoRecord;
                break;
            } else if self.is_end_of_file(ch) {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
                break;
            } else if self.is_delimiter(ch) {
                token.token_type = TokenType::Token;
                break;
            } else if self.is_escape(ch) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    // unexpected char after escape — keep both chars
                    token.content.push(ch as u8 as char);
                    token.content.push(self.reader.get_last_char() as u8 as char);
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap_or('\u{FFFD}'));
                }
                ch = self.reader.read().map_err(io_to_csv)?;
            } else {
                token.content.push(char::from_u32(ch as u32).unwrap_or('\u{FFFD}'));
                ch = self.reader.read().map_err(io_to_csv)?;
            }
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }

        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<()> {
        let start_line_number = self.get_current_line_number();
        loop {
            let c = self.reader.read().map_err(io_to_csv)?;

            if self.is_escape(c) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    token.content.push(c as u8 as char);
                    token.content.push(self.reader.get_last_char() as u8 as char);
                } else {
                    token.content.push(char::from_u32(unescaped as u32).unwrap_or('\u{FFFD}'));
                }
            } else if self.is_quote_char(c) {
                let next = self.reader.look_ahead().map_err(io_to_csv)?;
                if self.is_quote_char(next) {
                    // doubled quote -> append single quote char
                    let nc = self.reader.read().map_err(io_to_csv)?;
                    token.content.push(char::from_u32(nc as u32).unwrap_or('\u{FFFD}'));
                } else {
                    // token finish mark: skip whitespace until delimiter/EOL/EOF
                    loop {
                        let nc = self.reader.read().map_err(io_to_csv)?;
                        if self.is_delimiter(nc) {
                            token.token_type = TokenType::Token;
                            return Ok(());
                        } else if self.is_end_of_file(nc) {
                            token.token_type = TokenType::Eof;
                            token.is_ready = true;
                            return Ok(());
                        } else if self.read_end_of_line(nc)? {
                            token.token_type = TokenType::EoRecord;
                            return Ok(());
                        } else if !self.is_whitespace(nc) {
                            return Err(CsvError::Io {
                                msg: format!(
                                    "(line {}) invalid char between encapsulated token and delimiter",
                                    self.get_current_line_number()
                                ),
                            });
                        }
                    }
                }
            } else if self.is_end_of_file(c) {
                return Err(CsvError::Io {
                    msg: format!(
                        "(startline {}) EOF reached before encapsulated token finished",
                        start_line_number
                    ),
                });
            } else {
                token.content.push(char::from_u32(c as u32).unwrap_or('\u{FFFD}'));
            }
        }
    }

    /// Handle an escape sequence.
    /// Returns the unescaped char value, or END_OF_STREAM if next char is unexpected.
    /// Throws on EOF after escape.
    fn read_escape(&mut self) -> Result<i32> {
        let ch = self.reader.read().map_err(io_to_csv)?;
        match ch {
            x if x == 'r' as i32 => Ok(CR as i32),
            x if x == 'n' as i32 => Ok(LF as i32),
            x if x == 't' as i32 => Ok(TAB as i32),
            x if x == 'b' as i32 => Ok(BACKSPACE as i32),
            x if x == 'f' as i32 => Ok(FF as i32),
            x if x == CR as i32 => Ok(ch),
            x if x == LF as i32 => Ok(ch),
            x if x == FF as i32 => Ok(ch),
            x if x == TAB as i32 => Ok(ch),
            x if x == BACKSPACE as i32 => Ok(ch),
            x if x == END_OF_STREAM => Err(CsvError::Io {
                msg: "EOF whilst processing escape sequence".to_string(),
            }),
            _ => {
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    Ok(END_OF_STREAM)
                }
            }
        }
    }

    /// Greedily consume \r, \n, or \r\n. Sets first_eol on first occurrence.
    /// Returns true if ch is a line terminator.
    fn read_end_of_line(&mut self, mut ch: i32) -> Result<bool> {
        if ch == CR as i32 {
            let next = self.reader.look_ahead().map_err(io_to_csv)?;
            if next == LF as i32 {
                // consume the LF
                ch = self.reader.read().map_err(io_to_csv)?;
                let _ = ch; // suppress unused warning
                if self.first_eol.is_none() {
                    self.first_eol = Some(CRLF.to_string());
                }
            } else {
                if self.first_eol.is_none() {
                    self.first_eol = Some(CR_STRING.to_string());
                }
            }
        } else if ch == LF as i32 && self.first_eol.is_none() {
            self.first_eol = Some(LF_STRING.to_string());
        }
        Ok(ch == LF as i32 || ch == CR as i32)
    }

    // ---- char classifiers ----

    pub fn is_whitespace(&self, ch: i32) -> bool {
        !self.is_delimiter(ch) && ch >= 0 && {
            char::from_u32(ch as u32)
                .map(|c| c.is_whitespace())
                .unwrap_or(false)
        }
    }

    pub fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    pub fn is_end_of_file(&self, ch: i32) -> bool {
        ch == END_OF_STREAM
    }

    pub fn is_delimiter(&self, ch: i32) -> bool {
        ch == self.delimiter
    }

    pub fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    pub fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    pub fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.delimiter
            || ch == self.escape
            || ch == self.quote_char
            || ch == self.comment_start
    }

    // ---- delegating accessors ----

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
        self.reader.close()
    }
}

// ---- helpers ----

fn map_null_to_disabled(c: Option<char>) -> i32 {
    match c {
        None => DISABLED,
        Some(ch) => ch as i32,
    }
}

fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end_matches(|c: char| c.is_whitespace()).len();
    s.truncate(trimmed_len);
}

fn io_to_csv(e: std::io::Error) -> CsvError {
    CsvError::Io { msg: e.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CSVFormat;
    use crate::quote_mode::QuoteMode;
    use crate::reader::ExtendedBufferedReader;
    use crate::token::{Token, TokenType};

    /// Build a minimal CSVFormat struct literal directly for tests.
    fn fmt_default() -> CSVFormat {
        CSVFormat {
            delimiter: ',',
            quote_char: Some('"'),
            quote_mode: None,
            comment_marker: None,
            escape: None,
            ignore_surrounding_spaces: false,
            ignore_empty_lines: true,
            record_separator: Some("\r\n".to_string()),
            null_string: None,
            header_comments: None,
            header: None,
            skip_header_record: false,
            allow_missing_column_names: false,
            ignore_header_case: false,
            trim: false,
            trailing_delimiter: false,
            auto_flush: false,
            mutable_records: false,
        }
    }

    fn fmt_no_empty_lines() -> CSVFormat {
        CSVFormat { ignore_empty_lines: false, ..fmt_default() }
    }

    fn fmt_with_escape() -> CSVFormat {
        CSVFormat { escape: Some('\\'), ..fmt_default() }
    }

    fn fmt_with_comment() -> CSVFormat {
        CSVFormat { comment_marker: Some('#'), ..fmt_default() }
    }

    fn fmt_tdf() -> CSVFormat {
        CSVFormat {
            delimiter: '\t',
            ignore_surrounding_spaces: true,
            ..fmt_default()
        }
    }

    fn make_lexer(input: &str, format: CSVFormat) -> Lexer<std::io::Cursor<Vec<u8>>> {
        let reader = ExtendedBufferedReader::new(std::io::Cursor::new(input.as_bytes().to_vec()));
        Lexer::new(format, reader)
    }

    fn next(lexer: &mut Lexer<std::io::Cursor<Vec<u8>>>) -> (TokenType, String) {
        let mut tok = Token::new();
        lexer.next_token(&mut tok).unwrap();
        (tok.token_type, tok.content.clone())
    }

    #[test]
    fn test_simple_csv() {
        let mut lex = make_lexer("a,b,c\r\n", fmt_default());
        assert_eq!(next(&mut lex), (TokenType::Token, "a".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Token, "b".to_string()));
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "c".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Eof, "".to_string()));
    }

    #[test]
    fn test_empty_fields() {
        let mut lex = make_lexer(",", fmt_no_empty_lines());
        assert_eq!(next(&mut lex), (TokenType::Token, "".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Eof, "".to_string()));
    }

    #[test]
    fn test_quoted_simple() {
        let mut lex = make_lexer("\"hello\"", fmt_default());
        assert_eq!(next(&mut lex), (TokenType::Eof, "hello".to_string()));
    }

    #[test]
    fn test_quoted_with_embedded_quote() {
        let mut lex = make_lexer("\"he\"\"llo\"", fmt_default());
        assert_eq!(next(&mut lex), (TokenType::Eof, "he\"llo".to_string()));
    }

    #[test]
    fn test_quoted_with_delimiter() {
        let mut lex = make_lexer("\"a,b\",c\r\n", fmt_default());
        assert_eq!(next(&mut lex), (TokenType::Token, "a,b".to_string()));
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "c".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Eof, "".to_string()));
    }

    #[test]
    fn test_comment() {
        let mut lex = make_lexer("# this is a comment\na,b\n", fmt_with_comment());
        assert_eq!(next(&mut lex), (TokenType::Comment, "this is a comment".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Token, "a".to_string()));
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "b".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Eof, "".to_string()));
    }

    #[test]
    fn test_ignore_empty_lines() {
        let mut lex = make_lexer("\n\na,b\n", fmt_default());
        assert_eq!(next(&mut lex), (TokenType::Token, "a".to_string()));
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "b".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Eof, "".to_string()));
    }

    #[test]
    fn test_no_ignore_empty_lines() {
        let mut lex = make_lexer("\na,b\n", fmt_no_empty_lines());
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Token, "a".to_string()));
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "b".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Eof, "".to_string()));
    }

    #[test]
    fn test_crlf() {
        let mut lex = make_lexer("a\r\nb\r\n", fmt_no_empty_lines());
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "a".to_string()));
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "b".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Eof, "".to_string()));
        assert_eq!(lex.get_first_eol(), Some("\r\n"));
    }

    #[test]
    fn test_escape_in_simple_token() {
        let mut lex = make_lexer("a\\,b", fmt_with_escape());
        assert_eq!(next(&mut lex), (TokenType::Eof, "a,b".to_string()));
    }

    #[test]
    fn test_escape_n_r_t() {
        let mut lex = make_lexer("a\\nb", fmt_with_escape());
        let (tt, content) = next(&mut lex);
        assert_eq!(tt, TokenType::Eof);
        assert_eq!(content, "a\nb");
    }

    #[test]
    fn test_ignore_surrounding_spaces() {
        let mut lex = make_lexer("  a  \t  b  \n", fmt_tdf());
        assert_eq!(next(&mut lex), (TokenType::Token, "a".to_string()));
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "b".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Eof, "".to_string()));
    }

    #[test]
    fn test_eof_in_encapsulated_token_error() {
        let mut lex = make_lexer("\"unclosed", fmt_default());
        let mut tok = Token::new();
        let result = lex.next_token(&mut tok);
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("EOF reached before encapsulated token finished"));
    }

    #[test]
    fn test_invalid_char_between_token_and_delimiter_error() {
        let mut lex = make_lexer("\"hello\"x,", fmt_default());
        let mut tok = Token::new();
        let result = lex.next_token(&mut tok);
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("invalid char between encapsulated token and delimiter"));
    }

    #[test]
    fn test_trailing_delimiter_before_eof() {
        let mut lex = make_lexer("a,b,", fmt_no_empty_lines());
        assert_eq!(next(&mut lex), (TokenType::Token, "a".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Token, "b".to_string()));
        // after final ',' delimiter, c=EOF, last_char=','
        // is_delimiter(last_char=',') => true, so !is_delimiter=false => second EOF cond is false
        // enter while: isDelimiter(EOF)? No. eol? No. isQuote? No. isEOF? Yes -> EOF is_ready=true
        let (tt, _) = next(&mut lex);
        assert_eq!(tt, TokenType::Eof);
    }

    #[test]
    fn test_token_display() {
        let mut t = Token::new();
        t.token_type = TokenType::Token;
        t.content = "hello".to_string();
        assert_eq!(format!("{}", t), "Token [hello]");
    }

    #[test]
    fn test_token_reset() {
        let mut t = Token::new();
        t.token_type = TokenType::Token;
        t.content = "hello".to_string();
        t.is_ready = true;
        t.reset();
        assert_eq!(t.token_type, TokenType::Invalid);
        assert_eq!(t.content, "");
        assert!(!t.is_ready);
    }

    #[test]
    fn test_lf_only() {
        let mut lex = make_lexer("a\nb\n", fmt_no_empty_lines());
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "a".to_string()));
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "b".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Eof, "".to_string()));
        assert_eq!(lex.get_first_eol(), Some("\n"));
    }

    #[test]
    fn test_quoted_newline_inside() {
        let mut lex = make_lexer("\"a\nb\",c\n", fmt_no_empty_lines());
        assert_eq!(next(&mut lex), (TokenType::Token, "a\nb".to_string()));
        assert_eq!(next(&mut lex), (TokenType::EoRecord, "c".to_string()));
        assert_eq!(next(&mut lex), (TokenType::Eof, "".to_string()));
    }

    #[test]
    fn test_eof_after_escape_error() {
        let fmt = CSVFormat { escape: Some('\\'), ..fmt_no_empty_lines() };
        let mut lex = make_lexer("a\\", fmt);
        let mut tok = Token::new();
        let result = lex.next_token(&mut tok);
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("EOF whilst processing escape sequence"));
    }
}
