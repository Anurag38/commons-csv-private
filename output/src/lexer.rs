//! Port of Java `Lexer` — CSV tokenizer.
//!
//! Matches Java control flow exactly for EOF/CR/LF boundaries and
//! `isLastTokenDelimiter` state.

use crate::constants::{BACKSPACE, CR, CRLF, FF, LF, TAB, UNDEFINED};
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::reader::{ExtendedBufferedReader, EOF};
use crate::token::{Token, TokenType};

/// Sentinel meaning "this character/feature is disabled" (maps to Java UNDEFINED = -2).
const DISABLED: i32 = UNDEFINED;

/// Lexical analyzer — ports Java `Lexer`.
pub struct Lexer {
    reader: ExtendedBufferedReader,
    /// delimiter as chars
    delimiter: Vec<char>,
    /// scratch buffer for multi-char delimiter peek (length = delimiter.len() - 1)
    delimiter_buf: Vec<char>,
    /// scratch buffer for escape-delimiter peek (length = 2*delimiter.len() - 1)
    escape_delimiter_buf: Vec<char>,
    /// escape char as i32, or DISABLED
    escape: i32,
    /// quote char as i32, or DISABLED
    quote_char: i32,
    /// comment start char as i32, or DISABLED
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
    /// First end-of-line sequence encountered.
    first_eol: Option<String>,
    /// True if the last token ended with a delimiter.
    is_last_token_delimiter: bool,
}

impl Lexer {
    /// Create a new `Lexer` from a `CsvFormat` and an `ExtendedBufferedReader`.
    pub fn new(format: CsvFormat, reader: ExtendedBufferedReader) -> Self {
        let delimiter: Vec<char> = format.delimiter.chars().collect();
        let dlen = delimiter.len();
        let delimiter_buf = vec!['\0'; dlen.saturating_sub(1)];
        // escapeDelimiterBuf length = 2*delimiter.length - 1
        let escape_delimiter_buf = vec!['\0'; if dlen == 0 { 0 } else { 2 * dlen - 1 }];
        let escape = null_to_disabled(format.escape_char);
        let quote_char = null_to_disabled(format.quote_char);
        let comment_start = null_to_disabled(format.comment_marker);
        Lexer {
            reader,
            delimiter,
            delimiter_buf,
            escape_delimiter_buf,
            escape,
            quote_char,
            comment_start,
            ignore_surrounding_spaces: format.ignore_surrounding_spaces,
            ignore_empty_lines: format.ignore_empty_lines,
            lenient_eof: format.lenient_eof,
            trailing_data: format.trailing_data,
            first_eol: None,
            is_last_token_delimiter: false,
        }
    }

    // -----------------------------------------------------------------------
    // Accessors
    // -----------------------------------------------------------------------

    pub fn current_line_number(&self) -> u64 {
        self.reader.get_line_number()
    }

    pub fn character_position(&self) -> u64 {
        self.reader.get_position()
    }

    pub fn byte_position(&self) -> u64 {
        self.reader.get_bytes_read()
    }

    pub fn first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    pub fn close(mut self) -> Result<(), CsvError> {
        self.reader.close();
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Character classification helpers
    // -----------------------------------------------------------------------

    #[inline]
    fn is_end_of_file(&self, ch: i32) -> bool {
        ch == EOF
    }

    #[inline]
    fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    #[inline]
    fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    #[inline]
    fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    #[inline]
    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    /// True if `ch` is the start of a line (CR, LF, or UNDEFINED at start of file).
    #[inline]
    fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    // -----------------------------------------------------------------------
    // isDelimiter
    // -----------------------------------------------------------------------

    /// Tests whether `ch` starts a delimiter.  Consumes trailing chars of a
    /// multi-char delimiter as a side-effect.  Sets `is_last_token_delimiter`.
    fn is_delimiter(&mut self, ch: i32) -> Result<bool, CsvError> {
        self.is_last_token_delimiter = false;
        if self.delimiter.is_empty() || ch != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Multi-char delimiter: peek the rest
        let dlen = self.delimiter_buf.len(); // delimiter.len() - 1
        for c in self.delimiter_buf.iter_mut() {
            *c = '\0';
        }
        self.reader.peek_many(&mut self.delimiter_buf)?;
        for i in 0..dlen {
            if self.delimiter_buf[i] != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        // Consume them
        let count = self.reader.read_buf(&mut self.delimiter_buf)?;
        self.is_last_token_delimiter = count != EOF;
        Ok(self.is_last_token_delimiter)
    }

    // -----------------------------------------------------------------------
    // isEscapeDelimiter
    // -----------------------------------------------------------------------

    /// Tests if the next characters constitute an escape delimiter
    /// e.g. for delimiter "[|]" and escape '!': "![!|!]"
    fn is_escape_delimiter(&mut self) -> Result<bool, CsvError> {
        let _buf_len = self.escape_delimiter_buf.len();
        for c in self.escape_delimiter_buf.iter_mut() {
            *c = '\0';
        }
        self.reader.peek_many(&mut self.escape_delimiter_buf)?;
        if self.escape_delimiter_buf[0] != self.delimiter[0] {
            return Ok(false);
        }
        for i in 1..self.delimiter.len() {
            if self.escape_delimiter_buf[2 * i] != self.delimiter[i]
                || self.escape_delimiter_buf[2 * i - 1] as i32 != self.escape
            {
                return Ok(false);
            }
        }
        let count = self.reader.read_buf(&mut self.escape_delimiter_buf)?;
        Ok(count != EOF)
    }

    // -----------------------------------------------------------------------
    // readEndOfLine
    // -----------------------------------------------------------------------

    /// Greedily accepts \n, \r, \r\n.  Updates `first_eol`.
    fn read_end_of_line(&mut self, ch: i32) -> Result<bool, CsvError> {
        let mut cur = ch;
        if cur == CR as i32 && self.reader.peek()? == LF as i32 {
            cur = self.reader.read()?;
            if self.first_eol.is_none() {
                self.first_eol = Some(CRLF.to_string());
            }
        }
        if self.first_eol.is_none() {
            if cur == LF as i32 {
                self.first_eol = Some(LF.to_string());
            } else if cur == CR as i32 {
                self.first_eol = Some(CR.to_string());
            }
        }
        Ok(cur == LF as i32 || cur == CR as i32)
    }

    // -----------------------------------------------------------------------
    // readEscape
    // -----------------------------------------------------------------------

    /// Handle an escape sequence (the escape char has just been read).
    /// Returns the unescaped char as i32, or EOF if unexpected (caller must
    /// check `reader.get_last_char()` for the offending char).
    fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read()?;
        match ch {
            c if c == 'r' as i32 => Ok(CR as i32),
            c if c == 'n' as i32 => Ok(LF as i32),
            c if c == 't' as i32 => Ok(TAB as i32),
            c if c == 'b' as i32 => Ok(BACKSPACE as i32),
            c if c == 'f' as i32 => Ok(FF as i32),
            c if c == CR as i32
                || c == LF as i32
                || c == FF as i32
                || c == TAB as i32
                || c == BACKSPACE as i32 =>
            {
                Ok(ch)
            }
            EOF => Err(CsvError::InvalidInput(
                "EOF while processing escape sequence".to_string(),
            )),
            _ => {
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    Ok(EOF)
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // appendNextEscapedCharacterToToken
    // -----------------------------------------------------------------------

    fn append_next_escaped_character_to_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        if self.is_escape_delimiter()? {
            let delim: String = self.delimiter.iter().collect();
            token.content.push_str(&delim);
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                // unexpected char: append escape + last char
                let esc_ch = char::from_u32(self.escape as u32).unwrap_or('\0');
                let last_ch =
                    char::from_u32(self.reader.get_last_char() as u32).unwrap_or('\0');
                token.content.push(esc_ch);
                token.content.push(last_ch);
            } else {
                token.content.push(char::from_u32(unescaped as u32).unwrap_or('\0'));
            }
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // trimTrailingSpaces
    // -----------------------------------------------------------------------

    fn trim_trailing_spaces(content: &mut String) {
        let trimmed_len = content.trim_end().len();
        content.truncate(trimmed_len);
    }

    // -----------------------------------------------------------------------
    // parseSimpleToken
    // -----------------------------------------------------------------------

    fn parse_simple_token(&mut self, token: &mut Token, ch: i32) -> Result<(), CsvError> {
        let mut cur = ch;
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
                self.append_next_escaped_character_to_token(token)?;
            } else {
                token.content.push(char::from_u32(cur as u32).unwrap_or('\0'));
            }
            cur = self.reader.read()?;
        }
        if self.ignore_surrounding_spaces {
            Self::trim_trailing_spaces(&mut token.content);
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // parseEncapsulatedToken
    // -----------------------------------------------------------------------

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        token.is_quoted = true;
        let start_line_number = self.current_line_number();
        loop {
            let c = self.reader.read()?;
            if self.is_quote_char(c) {
                let next_peeked = self.reader.peek()?;
                if self.is_quote_char(next_peeked) {
                    // doubled quote → single quote in content
                    let c2 = self.reader.read()?;
                    token.content.push(char::from_u32(c2 as u32).unwrap_or('\0'));
                } else {
                    // end of encapsulated token: skip whitespace until delimiter
                    loop {
                        let c2 = self.reader.read()?;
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
                            token.content.push(char::from_u32(c2 as u32).unwrap_or('\0'));
                        } else if !(c2 as u8 as char).is_whitespace() {
                            return Err(CsvError::InvalidInput(format!(
                                "Invalid character between encapsulated token and delimiter at line: {}, position: {}",
                                self.current_line_number(),
                                self.character_position()
                            )));
                        }
                    }
                }
            } else if self.is_escape(c) {
                self.append_next_escaped_character_to_token(token)?;
            } else if self.is_end_of_file(c) {
                if self.lenient_eof {
                    token.token_type = TokenType::Eof;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(CsvError::InvalidInput(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line_number
                )));
            } else {
                token.content.push(char::from_u32(c as u32).unwrap_or('\0'));
            }
        }
    }

    // -----------------------------------------------------------------------
    // nextToken
    // -----------------------------------------------------------------------

    /// Returns the next token (filling `token` in-place).
    pub fn next_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let mut last_char = self.reader.get_last_char();
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // Skip empty lines if requested
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = TokenType::Eof;
                    return Ok(());
                }
            }
        }

        // EOF check
        if self.is_end_of_file(last_char)
            || (!self.is_last_token_delimiter && self.is_end_of_file(c))
        {
            token.token_type = TokenType::Eof;
            return Ok(());
        }

        // Comment detection
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            match self.reader.read_line()? {
                None => {
                    token.token_type = TokenType::Eof;
                    return Ok(());
                }
                Some(line) => {
                    let comment = line.trim().to_string();
                    token.content.push_str(&comment);
                    token.token_type = TokenType::Comment;
                    return Ok(());
                }
            }
        }

        // Main token loop
        while token.token_type == TokenType::Invalid {
            let mut delimiter = false;

            // Ignore leading whitespace if configured
            if self.ignore_surrounding_spaces {
                while (c as u32 <= 0x10FFFF && char::from_u32(c as u32).is_some_and(|ch| ch.is_whitespace())) && !eol {
                    if self.is_delimiter(c)? {
                        delimiter = true;
                        break;
                    }
                    c = self.reader.read()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if delimiter || self.is_delimiter(c)? {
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
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Helper
// ---------------------------------------------------------------------------

fn null_to_disabled(c: Option<char>) -> i32 {
    match c {
        None => DISABLED,
        Some(ch) => ch as i32,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duplicate_header_mode::DuplicateHeaderMode;
    use crate::quote_mode::QuoteMode;

    fn make_format(
        delimiter: &str,
        quote: Option<char>,
        escape: Option<char>,
        comment: Option<char>,
        ignore_surrounding: bool,
        ignore_empty: bool,
        lenient_eof: bool,
        trailing_data: bool,
    ) -> CsvFormat {
        CsvFormat {
            delimiter: delimiter.to_string(),
            quote_char: quote,
            escape_char: escape,
            comment_marker: comment,
            record_separator: "\r\n".to_string(),
            null_string: None,
            quote_mode: Some(QuoteMode::Minimal),
            ignore_empty_lines: ignore_empty,
            ignore_surrounding_spaces: ignore_surrounding,
            trim: false,
            trailing_delimiter: false,
            skip_header_record: false,
            allow_missing_column_names: false,
            ignore_header_case: false,
            lenient_eof,
            trailing_data,
            duplicate_header_mode: DuplicateHeaderMode::AllowAll,
            max_rows: -1,
            header: None,
            header_comments: None,
            auto_flush: false,
            quoted_null_string: None,
        }
    }

    fn csv_format() -> CsvFormat {
        make_format(",", Some('"'), None, None, false, true, false, false)
    }

    fn make_lexer(input: &str) -> Lexer {
        let reader = ExtendedBufferedReader::new(std::io::Cursor::new(input.to_string().into_bytes()));
        Lexer::new(csv_format(), reader)
    }

    fn make_lexer_fmt(input: &str, fmt: CsvFormat) -> Lexer {
        let reader = ExtendedBufferedReader::new(std::io::Cursor::new(input.to_string().into_bytes()));
        Lexer::new(fmt, reader)
    }

    fn next(lexer: &mut Lexer) -> Token {
        let mut t = Token::new();
        lexer.next_token(&mut t).unwrap();
        t
    }

    // -----------------------------------------------------------------------
    // Basic token splitting
    // -----------------------------------------------------------------------

    #[test]
    fn test_simple_tokens() {
        let mut lex = make_lexer("a,b,c");
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::Token);
        assert_eq!(t2.content, "b");
        let t3 = next(&mut lex);
        assert_eq!(t3.token_type, TokenType::Eof);
        assert_eq!(t3.content, "c");
    }

    #[test]
    fn test_eorecord_on_newline() {
        let mut lex = make_lexer("a,b\nc,d");
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::EoRecord);
        assert_eq!(t2.content, "b");
        let t3 = next(&mut lex);
        assert_eq!(t3.token_type, TokenType::Token);
        let t4 = next(&mut lex);
        assert_eq!(t4.token_type, TokenType::Eof);
        assert_eq!(t4.content, "d");
    }

    #[test]
    fn test_empty_input() {
        let mut lex = make_lexer("");
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
    }

    // -----------------------------------------------------------------------
    // Quoting
    // -----------------------------------------------------------------------

    #[test]
    fn test_quoted_token() {
        let mut lex = make_lexer("\"hello world\",next");
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "hello world");
        assert!(t1.is_quoted);
        let t2 = next(&mut lex);
        assert_eq!(t2.content, "next");
    }

    #[test]
    fn test_doubled_quote_escape() {
        let mut lex = make_lexer("\"a\"\"b\"");
        let t = next(&mut lex);
        assert_eq!(t.content, "a\"b");
        assert!(t.is_quoted);
        assert_eq!(t.token_type, TokenType::Eof);
    }

    #[test]
    fn test_quoted_with_comma() {
        let mut lex = make_lexer("\"a,b\",c");
        let t1 = next(&mut lex);
        assert_eq!(t1.content, "a,b");
        assert_eq!(t1.token_type, TokenType::Token);
        let t2 = next(&mut lex);
        assert_eq!(t2.content, "c");
    }

    #[test]
    fn test_quoted_multiline() {
        let mut lex = make_lexer("\"a\nb\"");
        let t = next(&mut lex);
        assert_eq!(t.content, "a\nb");
        assert!(t.is_quoted);
    }

    // -----------------------------------------------------------------------
    // Escaping
    // -----------------------------------------------------------------------

    #[test]
    fn test_escape_backslash() {
        let fmt = make_format(",", Some('"'), Some('\\'), None, false, true, false, false);
        let mut lex = make_lexer_fmt("a\\,b", fmt);
        let t = next(&mut lex);
        assert_eq!(t.content, "a,b");
        assert_eq!(t.token_type, TokenType::Eof);
    }

    #[test]
    fn test_escape_newline_codes() {
        let fmt = make_format(",", Some('"'), Some('\\'), None, false, true, false, false);
        let mut lex = make_lexer_fmt("\\n\\r\\t", fmt);
        let t = next(&mut lex);
        assert_eq!(t.content, "\n\r\t");
    }

    // -----------------------------------------------------------------------
    // Multi-char delimiter
    // -----------------------------------------------------------------------

    #[test]
    fn test_multichar_delimiter() {
        let fmt = make_format("::", Some('"'), None, None, false, true, false, false);
        let mut lex = make_lexer_fmt("a::b::c", fmt);
        let t1 = next(&mut lex);
        assert_eq!(t1.content, "a");
        assert_eq!(t1.token_type, TokenType::Token);
        let t2 = next(&mut lex);
        assert_eq!(t2.content, "b");
        assert_eq!(t2.token_type, TokenType::Token);
        let t3 = next(&mut lex);
        assert_eq!(t3.content, "c");
        assert_eq!(t3.token_type, TokenType::Eof);
    }

    // -----------------------------------------------------------------------
    // CRLF
    // -----------------------------------------------------------------------

    #[test]
    fn test_crlf_eol() {
        let mut lex = make_lexer("a,b\r\nc,d");
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::EoRecord);
        assert_eq!(t2.content, "b");
    }

    #[test]
    fn test_first_eol_crlf() {
        let mut lex = make_lexer("a\r\nb");
        next(&mut lex);
        next(&mut lex);
        assert_eq!(lex.first_eol(), Some("\r\n"));
    }

    #[test]
    fn test_first_eol_lf() {
        let mut lex = make_lexer("a\nb");
        next(&mut lex);
        next(&mut lex);
        assert_eq!(lex.first_eol(), Some("\n"));
    }

    // -----------------------------------------------------------------------
    // Comment
    // -----------------------------------------------------------------------

    #[test]
    fn test_comment_line() {
        let fmt = make_format(",", Some('"'), None, Some('#'), false, true, false, false);
        let mut lex = make_lexer_fmt("#this is a comment\ndata", fmt);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Comment);
        assert_eq!(t.content, "this is a comment");
        let t2 = next(&mut lex);
        assert_eq!(t2.content, "data");
    }

    // -----------------------------------------------------------------------
    // Empty lines
    // -----------------------------------------------------------------------

    #[test]
    fn test_ignore_empty_lines() {
        let fmt = make_format(",", Some('"'), None, None, false, true, false, false);
        let mut lex = make_lexer_fmt("\n\na,b", fmt);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Token);
        assert_eq!(t.content, "a");
    }

    #[test]
    fn test_no_ignore_empty_lines() {
        let fmt = make_format(",", Some('"'), None, None, false, false, false, false);
        let mut lex = make_lexer_fmt("\na,b", fmt);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::EoRecord);
        assert_eq!(t.content, "");
    }

    // -----------------------------------------------------------------------
    // EOF in quote
    // -----------------------------------------------------------------------

    #[test]
    fn test_eof_in_quote_lenient() {
        let fmt = make_format(",", Some('"'), None, None, false, true, true, false);
        let mut lex = make_lexer_fmt("\"unclosed", fmt);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert!(t.is_ready);
        assert_eq!(t.content, "unclosed");
    }

    #[test]
    fn test_eof_in_quote_strict() {
        let fmt = make_format(",", Some('"'), None, None, false, true, false, false);
        let mut lex = make_lexer_fmt("\"unclosed", fmt);
        let mut t = Token::new();
        let result = lex.next_token(&mut t);
        assert!(result.is_err());
    }

    // -----------------------------------------------------------------------
    // ignoreSurroundingSpaces
    // -----------------------------------------------------------------------

    #[test]
    fn test_ignore_surrounding_spaces() {
        let fmt = make_format(",", Some('"'), None, None, true, true, false, false);
        let mut lex = make_lexer_fmt("  a  ,  b  ", fmt);
        let t1 = next(&mut lex);
        assert_eq!(t1.content, "a");
        let t2 = next(&mut lex);
        assert_eq!(t2.content, "b");
    }

    // -----------------------------------------------------------------------
    // Whitespace character check matches Java (using char::is_whitespace)
    // -----------------------------------------------------------------------

    #[test]
    fn test_empty_quoted_field() {
        let mut lex = make_lexer("\"\",b");
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "");
        assert!(t1.is_quoted);
    }
}
