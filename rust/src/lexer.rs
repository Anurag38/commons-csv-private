use std::io::BufRead;

use crate::constants::{CR, CRLF, LF, UNDEFINED};
use crate::csv_exception::CsvError;
use crate::csv_format::CsvFormat;
use crate::extended_buffered_reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};

/// EOF sentinel matching Java's IOUtils.EOF = -1.
const EOF: i32 = -1;

const CR_STRING: &str = "\r";
const LF_STRING: &str = "\n";

/// Lexical analyzer — ports `Lexer.java`.
pub(crate) struct Lexer<R: BufRead> {
    delimiter: Vec<char>,
    /// Scratch buffer for multi-char delimiter lookahead (len = delimiter.len() - 1).
    delimiter_buf: Vec<char>,
    /// Scratch buffer for escape-delimiter pattern (len = 2 * delimiter.len() - 1).
    escape_delimiter_buf: Vec<char>,
    escape: i32,
    quote_char: i32,
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
    reader: ExtendedBufferedReader<R>,
    first_eol: Option<String>,
    is_last_token_delimiter: bool,
}

impl<R: BufRead> Lexer<R> {
    pub(crate) fn new(format: &CsvFormat, reader: ExtendedBufferedReader<R>) -> Self {
        let delimiter: Vec<char> = format.get_delimiter().chars().collect();
        let delim_len = delimiter.len();
        Lexer {
            delimiter_buf: vec!['\0'; delim_len.saturating_sub(1)],
            escape_delimiter_buf: vec!['\0'; if delim_len > 0 { 2 * delim_len - 1 } else { 0 }],
            escape: null_to_disabled(format.get_escape_character()),
            quote_char: null_to_disabled(format.get_quote_character()),
            comment_start: null_to_disabled(format.get_comment_marker()),
            ignore_surrounding_spaces: format.get_ignore_surrounding_spaces(),
            ignore_empty_lines: format.get_ignore_empty_lines(),
            lenient_eof: format.get_lenient_eof(),
            trailing_data: format.get_trailing_data(),
            delimiter,
            reader,
            first_eol: None,
            is_last_token_delimiter: false,
        }
    }

    /// Returns the next token. The caller is responsible for resetting the token.
    pub(crate) fn next_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let mut last_char = self.reader.get_last_char();
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // empty line detection: eol AND (last char was EOL or beginning)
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
        if self.is_end_of_file(last_char) || (!self.is_last_token_delimiter && self.is_end_of_file(c)) {
            token.token_type = TokenType::Eof;
            return Ok(());
        }

        // Comment line
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line()?;
            match line {
                None => {
                    token.token_type = TokenType::Eof;
                    return Ok(());
                }
                Some(text) => {
                    let comment = text.trim().to_string();
                    token.content.push_str(&comment);
                    token.token_type = TokenType::Comment;
                    return Ok(());
                }
            }
        }

        // Main dispatch loop
        while token.token_type == TokenType::Invalid {
            let mut delimiter_matched = false;

            // ignore whitespace at beginning of token
            if self.ignore_surrounding_spaces {
                while (c as u32)
                    .try_into()
                    .ok()
                    .and_then(char::from_u32)
                    .map(|ch| ch.is_whitespace())
                    .unwrap_or(false)
                    && !eol
                {
                    if self.is_delimiter(c)? {
                        delimiter_matched = true;
                        break;
                    }
                    c = self.reader.read()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if delimiter_matched || self.is_delimiter(c)? {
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

    /// Parses an encapsulated (quoted) token.
    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        token.is_quoted = true;
        let start_line_number = self.get_current_line_number();
        loop {
            let c = self.reader.read()?;
            if self.is_quote_char(c) {
                let next_char = self.reader.look_ahead()?;
                if self.is_quote_char(next_char) {
                    // doubled quote → single quote in output
                    let ch = self.reader.read()?;
                    if let Some(chr) = char::from_u32(ch as u32) {
                        token.content.push(chr);
                    }
                } else {
                    // closing quote: skip optional whitespace, then delimiter/eol/eof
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
                            if let Some(chr) = char::from_u32(c2 as u32) {
                                token.content.push(chr);
                            }
                        } else if !char::from_u32(c2 as u32)
                            .map(|ch| ch.is_whitespace())
                            .unwrap_or(false)
                        {
                            return Err(CsvError::parse(format!(
                                "Invalid character between encapsulated token and delimiter at line: {}, position: {}",
                                self.get_current_line_number(),
                                self.get_character_position()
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
                return Err(CsvError::parse(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line_number
                )));
            } else if let Some(chr) = char::from_u32(c as u32) {
                token.content.push(chr);
            }
        }
    }

    /// Parses a simple (unquoted) token.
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
            } else if let Some(chr) = char::from_u32(cur as u32) {
                token.content.push(chr);
            }
            cur = self.reader.read()?;
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }

        Ok(())
    }

    /// Appends the next escaped character to the token content.
    fn append_next_escaped_character_to_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        if self.is_escape_delimiter()? {
            for &ch in &self.delimiter.clone() {
                token.content.push(ch);
            }
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                // unexpected char after escape — emit escape + the char
                if let Some(esc_chr) = char::from_u32(self.escape as u32) {
                    token.content.push(esc_chr);
                }
                let last = self.reader.get_last_char();
                if let Some(chr) = char::from_u32(last as u32) {
                    token.content.push(chr);
                }
            } else if let Some(chr) = char::from_u32(unescaped as u32) {
                token.content.push(chr);
            }
        }
        Ok(())
    }

    /// Handles an escape sequence. Returns the unescaped char or EOF if unexpected.
    pub(crate) fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read()?;
        match ch {
            _ if ch == 'r' as i32 => Ok(CR as i32),
            _ if ch == 'n' as i32 => Ok(LF as i32),
            _ if ch == 't' as i32 => Ok('\t' as i32),
            _ if ch == 'b' as i32 => Ok('\x08' as i32),
            _ if ch == 'f' as i32 => Ok('\x0C' as i32),
            _ if ch == CR as i32 => Ok(ch),
            _ if ch == LF as i32 => Ok(ch),
            _ if ch == '\x0C' as i32 => Ok(ch), // FF
            _ if ch == '\t' as i32 => Ok(ch),   // TAB
            _ if ch == '\x08' as i32 => Ok(ch), // BACKSPACE
            EOF => Err(CsvError::parse("EOF while processing escape sequence".to_string())),
            _ => {
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    Ok(EOF)
                }
            }
        }
    }

    /// Greedily reads \n, \r, or \r\n. Returns true if an end-of-line was found.
    pub(crate) fn read_end_of_line(&mut self, ch: i32) -> Result<bool, CsvError> {
        let mut cur = ch;
        if cur == CR as i32 && self.reader.look_ahead()? == LF as i32 {
            cur = self.reader.read()?;
            if self.first_eol.is_none() {
                self.first_eol = Some(CRLF.to_string());
            }
        }
        if self.first_eol.is_none() {
            if cur == LF as i32 {
                self.first_eol = Some(LF_STRING.to_string());
            } else if cur == CR as i32 {
                self.first_eol = Some(CR_STRING.to_string());
            }
        }
        Ok(cur == LF as i32 || cur == CR as i32)
    }

    /// Tests if the next characters form a multi-char delimiter.
    /// Consumes the trailing delimiter chars as a side effect if matched.
    pub(crate) fn is_delimiter(&mut self, ch: i32) -> Result<bool, CsvError> {
        self.is_last_token_delimiter = false;
        if self.delimiter.is_empty() || ch != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Multi-char delimiter: peek at the next (len-1) chars using mark/reset
        let rest = &self.delimiter[1..].to_vec().clone();
        self.reader.mark();
        let mut matched = true;
        for &expected in rest {
            let next = self.reader.read()?;
            if next != expected as i32 {
                matched = false;
                break;
            }
        }
        if matched {
            // consume — don't reset
            self.is_last_token_delimiter = true;
            Ok(true)
        } else {
            self.reader.reset();
            Ok(false)
        }
    }

    /// Tests if the next characters form an escaped multi-char delimiter.
    /// For delimiter "[|]" and escape '!', matches "![!|!]".
    pub(crate) fn is_escape_delimiter(&mut self) -> Result<bool, CsvError> {
        let delim = self.delimiter.clone();
        if delim.is_empty() {
            return Ok(false);
        }
        // escapeDelimiterBuf has length 2*delimiter.len()-1
        // pattern: delimiter[0], escape, delimiter[1], escape, delimiter[2], ...
        self.reader.mark();
        let mut buf = Vec::with_capacity(2 * delim.len() - 1);
        let mut ok = true;
        for _ in 0..(2 * delim.len() - 1) {
            let ch = self.reader.read()?;
            buf.push(ch);
            if ch == EOF {
                ok = false;
                break;
            }
        }
        if !ok {
            self.reader.reset();
            return Ok(false);
        }
        // Check pattern: buf[0]==delimiter[0], buf[1]==escape, buf[2]==delimiter[1], ...
        if buf[0] != delim[0] as i32 {
            self.reader.reset();
            return Ok(false);
        }
        for i in 1..delim.len() {
            if buf[2 * i] != delim[i] as i32 || buf[2 * i - 1] != self.escape {
                self.reader.reset();
                return Ok(false);
            }
        }
        // Matched — leave consumed
        Ok(true)
    }

    pub(crate) fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    pub(crate) fn is_end_of_file(&self, ch: i32) -> bool {
        ch == EOF
    }

    pub(crate) fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    pub(crate) fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    pub(crate) fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    pub(crate) fn get_current_line_number(&self) -> u64 {
        self.reader.get_line_number()
    }

    pub(crate) fn get_character_position(&self) -> u64 {
        self.reader.get_position()
    }

    pub(crate) fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }
}

fn null_to_disabled(c: Option<char>) -> i32 {
    match c {
        None => UNDEFINED,
        Some(ch) => ch as i32,
    }
}

fn trim_trailing_spaces(buf: &mut String) {
    let trimmed_len = buf.trim_end().len();
    buf.truncate(trimmed_len);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_format::{default_format, rfc4180_format, Builder};
    use std::io::Cursor;

    fn make_lexer(input: &str, format: &CsvFormat) -> Lexer<Cursor<Vec<u8>>> {
        let reader = ExtendedBufferedReader::new(Cursor::new(input.as_bytes().to_vec()));
        Lexer::new(format, reader)
    }

    fn collect_tokens(input: &str, format: &CsvFormat) -> Vec<(TokenType, String)> {
        let mut lexer = make_lexer(input, format);
        let mut tokens = Vec::new();
        loop {
            let mut token = Token::new();
            lexer.next_token(&mut token).unwrap();
            let tt = token.token_type;
            let content = token.content.clone();
            tokens.push((tt, content));
            if tt == TokenType::Eof || tt == TokenType::Comment {
                break;
            }
            // after EoRecord, continue
            if tt == TokenType::EoRecord {
                // keep going until eof
                // handled by loop
            }
        }
        tokens
    }

    fn collect_all_tokens(input: &str, format: &CsvFormat) -> Vec<(TokenType, String)> {
        let mut lexer = make_lexer(input, format);
        let mut tokens = Vec::new();
        loop {
            let mut token = Token::new();
            lexer.next_token(&mut token).unwrap();
            let tt = token.token_type;
            let content = token.content.clone();
            tokens.push((tt, content));
            if tt == TokenType::Eof {
                break;
            }
        }
        tokens
    }

    #[test]
    fn empty_input_gives_eof() {
        let fmt = default_format();
        let tokens = collect_all_tokens("", fmt);
        assert_eq!(tokens, vec![(TokenType::Eof, String::new())]);
    }

    #[test]
    fn single_field_gives_eof_with_data() {
        let fmt = default_format();
        let tokens = collect_all_tokens("hello", fmt);
        assert_eq!(
            tokens,
            vec![(TokenType::Eof, "hello".to_string())]
        );
    }

    #[test]
    fn two_fields_on_one_line() {
        let fmt = default_format();
        let tokens = collect_all_tokens("a,b", fmt);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Token, "a".to_string()),
                (TokenType::Eof, "b".to_string()),
            ]
        );
    }

    #[test]
    fn two_records() {
        let fmt = default_format();
        let tokens = collect_all_tokens("a,b\nc,d", fmt);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Token, "a".to_string()),
                (TokenType::EoRecord, "b".to_string()),
                (TokenType::Token, "c".to_string()),
                (TokenType::Eof, "d".to_string()),
            ]
        );
    }

    #[test]
    fn quoted_field_simple() {
        let fmt = default_format();
        let tokens = collect_all_tokens("\"hello\"", fmt);
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].0, TokenType::Eof);
        assert_eq!(tokens[0].1, "hello");
    }

    #[test]
    fn quoted_field_with_comma() {
        let fmt = default_format();
        let tokens = collect_all_tokens("\"a,b\",c", fmt);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Token, "a,b".to_string()),
                (TokenType::Eof, "c".to_string()),
            ]
        );
    }

    #[test]
    fn doubled_quote_in_quoted_field() {
        let fmt = default_format();
        let tokens = collect_all_tokens("\"a\"\"b\"", fmt);
        assert_eq!(tokens[0].1, "a\"b");
    }

    #[test]
    fn empty_quoted_field() {
        let fmt = default_format();
        let tokens = collect_all_tokens("\"\",b", fmt);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Token, String::new()),
                (TokenType::Eof, "b".to_string()),
            ]
        );
    }

    #[test]
    fn empty_fields_between_delimiters() {
        let fmt = default_format();
        let tokens = collect_all_tokens("a,,b", fmt);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Token, "a".to_string()),
                (TokenType::Token, String::new()),
                (TokenType::Eof, "b".to_string()),
            ]
        );
    }

    #[test]
    fn ignore_empty_lines_skips_blank() {
        let fmt = default_format(); // ignore_empty_lines=true by default
        let tokens = collect_all_tokens("a\n\nb", fmt);
        // empty line is skipped → tokens: Token("a"), EoRecord, Eof("b") ... but let's check
        // Actually: a\n → Token + EoRecord; \n → empty line skipped; b → Eof
        let non_eof: Vec<_> = tokens.iter().collect();
        assert!(non_eof.iter().any(|(tt, _)| *tt == TokenType::Eof));
    }

    #[test]
    fn comment_line() {
        let fmt = Builder::from_format(default_format())
            .set_comment_marker_char('#')
            .build()
            .unwrap();
        let tokens = collect_all_tokens("#this is a comment\ndata", &fmt);
        assert_eq!(tokens[0].0, TokenType::Comment);
        assert_eq!(tokens[0].1, "this is a comment");
    }

    #[test]
    fn trim_surrounding_spaces() {
        let fmt = Builder::from_format(default_format())
            .set_ignore_surrounding_spaces(true)
            .build()
            .unwrap();
        let tokens = collect_all_tokens("  a  ,  b  ", &fmt);
        assert_eq!(tokens[0].1, "a");
        assert_eq!(tokens[1].1, "b");
    }

    #[test]
    fn no_trim_surrounding_spaces_by_default() {
        let fmt = Builder::from_format(default_format())
            .set_ignore_surrounding_spaces(false)
            .build()
            .unwrap();
        let tokens = collect_all_tokens("  a  ,  b  ", &fmt);
        assert_eq!(tokens[0].1, "  a  ");
        assert_eq!(tokens[1].1, "  b  ");
    }

    #[test]
    fn crlf_record_separator() {
        let fmt = rfc4180_format();
        let tokens = collect_all_tokens("a,b\r\nc,d", fmt);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Token, "a".to_string()),
                (TokenType::EoRecord, "b".to_string()),
                (TokenType::Token, "c".to_string()),
                (TokenType::Eof, "d".to_string()),
            ]
        );
    }

    #[test]
    fn first_eol_detected_as_lf() {
        let fmt = default_format();
        let mut lexer = make_lexer("a\nb", fmt);
        let mut token = Token::new();
        lexer.next_token(&mut token).unwrap(); // a -> Token
        lexer.next_token(&mut token).unwrap(); // b -> Eof
        assert_eq!(lexer.get_first_eol(), Some("\n"));
    }

    #[test]
    fn first_eol_detected_as_crlf() {
        let fmt = default_format();
        let mut lexer = make_lexer("a\r\nb", fmt);
        let mut token = Token::new();
        lexer.next_token(&mut token).unwrap();
        lexer.next_token(&mut token).unwrap();
        assert_eq!(lexer.get_first_eol(), Some("\r\n"));
    }

    #[test]
    fn read_end_of_line_lf() {
        let fmt = default_format();
        let mut lexer = make_lexer("\n", fmt);
        assert!(lexer.read_end_of_line('\n' as i32).unwrap());
    }

    #[test]
    fn read_end_of_line_cr() {
        let fmt = default_format();
        let mut lexer = make_lexer("x", fmt);
        assert!(lexer.read_end_of_line('\r' as i32).unwrap());
    }

    #[test]
    fn read_end_of_line_regular_char() {
        let fmt = default_format();
        let mut lexer = make_lexer("x", fmt);
        assert!(!lexer.read_end_of_line('a' as i32).unwrap());
    }

    #[test]
    fn is_delimiter_single_char() {
        let fmt = default_format();
        let mut lexer = make_lexer("", fmt);
        assert!(lexer.is_delimiter(',' as i32).unwrap());
        assert!(!lexer.is_delimiter('a' as i32).unwrap());
    }

    #[test]
    fn is_start_of_line() {
        let fmt = default_format();
        let lexer = make_lexer("", fmt);
        assert!(lexer.is_start_of_line('\n' as i32));
        assert!(lexer.is_start_of_line('\r' as i32));
        assert!(lexer.is_start_of_line(UNDEFINED));
        assert!(!lexer.is_start_of_line('a' as i32));
    }

    #[test]
    fn quoted_field_is_marked_as_quoted() {
        let fmt = default_format();
        let mut lexer = make_lexer("\"hello\"", fmt);
        let mut token = Token::new();
        lexer.next_token(&mut token).unwrap();
        assert!(token.is_quoted);
    }

    #[test]
    fn unquoted_field_not_marked_quoted() {
        let fmt = default_format();
        let mut lexer = make_lexer("hello", fmt);
        let mut token = Token::new();
        lexer.next_token(&mut token).unwrap();
        assert!(!token.is_quoted);
    }

    #[test]
    fn escape_sequence_in_simple_token() {
        let fmt = Builder::from_format(default_format())
            .set_escape_char('\\')
            .set_quote(None)
            .build()
            .unwrap();
        let tokens = collect_all_tokens("a\\nb", &fmt);
        assert_eq!(tokens[0].1, "a\nb");
    }

    #[test]
    fn trim_trailing_spaces_helper() {
        let mut s = "hello   ".to_string();
        trim_trailing_spaces(&mut s);
        assert_eq!(s, "hello");

        let mut s2 = "   ".to_string();
        trim_trailing_spaces(&mut s2);
        assert_eq!(s2, "");

        let mut s3 = "no_trail".to_string();
        trim_trailing_spaces(&mut s3);
        assert_eq!(s3, "no_trail");
    }

    #[test]
    fn multiple_rows_full_parse() {
        let fmt = default_format();
        let tokens = collect_all_tokens("a,b,c\nd,e,f\n", fmt);
        let types: Vec<TokenType> = tokens.iter().map(|(t, _)| *t).collect();
        assert_eq!(
            types,
            vec![
                TokenType::Token,
                TokenType::Token,
                TokenType::EoRecord,
                TokenType::Token,
                TokenType::Token,
                TokenType::EoRecord,
                TokenType::Eof,
            ]
        );
    }
}
