use std::io::Read;

use crate::constants::{BACKSPACE, CR, END_OF_STREAM, FF, LF, TAB, UNDEFINED};
use crate::csv_format::CsvFormat;
use crate::error::CsvError;
use crate::extended_buffered_reader::ExtendedBufferedReader;
use crate::token::{Token, Type};

/// Sentinel char used when a feature (quote, escape, comment) is not configured.
/// Value 0xFFFE won't be confused with EOF (-1) and won't appear as a real text char.
const DISABLED: char = '\u{FFFE}';

pub(crate) struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    delimiter: char,
    escape: char,
    quote_char: char,
    comment_start: char,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    first_eol: Option<String>,
}

impl<R: Read> Lexer<R> {
    pub(crate) fn new(format: &CsvFormat, reader: ExtendedBufferedReader<R>) -> Self {
        Lexer {
            reader,
            delimiter: format.get_delimiter(),
            escape: format.get_escape_character().unwrap_or(DISABLED),
            quote_char: format.get_quote_character().unwrap_or(DISABLED),
            comment_start: format.get_comment_marker().unwrap_or(DISABLED),
            ignore_surrounding_spaces: format.get_ignore_surrounding_spaces(),
            ignore_empty_lines: format.get_ignore_empty_lines(),
            first_eol: None,
        }
    }

    pub(crate) fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    pub(crate) fn get_current_line_number(&self) -> u64 {
        self.reader.get_current_line_number()
    }

    pub(crate) fn get_character_position(&self) -> u64 {
        self.reader.get_position()
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    pub(crate) fn close(&mut self) {
        self.reader.close();
    }

    /// Returns the next token. The caller passes a mutable token which is reset/filled.
    pub(crate) fn next_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let mut last_char = self.reader.get_last_char();

        let mut c = self.reader.read_char()?;
        let mut eol = self.read_end_of_line(c)?;

        // Skip empty lines
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read_char()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = Type::Eof;
                    return Ok(());
                }
            }
        }

        // Check for EOF
        if self.is_end_of_file(last_char) || (!self.is_delimiter(last_char) && self.is_end_of_file(c)) {
            token.token_type = Type::Eof;
            return Ok(());
        }

        // Check for comment line
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line()?;
            match line {
                None => {
                    token.token_type = Type::Eof;
                    return Ok(());
                }
                Some(line) => {
                    let comment = line.trim().to_string();
                    token.content.push_str(&comment);
                    token.token_type = Type::Comment;
                    return Ok(());
                }
            }
        }

        // Main token loop
        while token.token_type == Type::Invalid {
            // Strip leading whitespace
            if self.ignore_surrounding_spaces {
                while self.is_whitespace(c) && !eol {
                    c = self.reader.read_char()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if self.is_delimiter(c) {
                token.token_type = Type::Token;
            } else if eol {
                token.token_type = Type::Eorecord;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token)?;
            } else if self.is_end_of_file(c) {
                token.token_type = Type::Eof;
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
                token.token_type = Type::Eorecord;
                break;
            } else if self.is_end_of_file(ch) {
                token.token_type = Type::Eof;
                token.is_ready = true;
                break;
            } else if self.is_delimiter(ch) {
                token.token_type = Type::Token;
                break;
            } else if self.is_escape(ch) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    // unexpected char after escape: keep escape char + last char read
                    let escape_ch = ch as u8 as char;
                    let last = self.reader.get_last_char();
                    token.content.push(escape_ch);
                    if let Some(lc) = char::from_u32(last as u32) {
                        token.content.push(lc);
                    }
                } else if let Some(uc) = char::from_u32(unescaped as u32) {
                    token.content.push(uc);
                }
                ch = self.reader.read_char()?;
            } else {
                if let Some(c) = char::from_u32(ch as u32) {
                    token.content.push(c);
                }
                ch = self.reader.read_char()?;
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
            let c = self.reader.read_char()?;

            if self.is_escape(c) {
                let unescaped = self.read_escape()?;
                if unescaped == END_OF_STREAM {
                    let escape_ch = c as u8 as char;
                    let last = self.reader.get_last_char();
                    token.content.push(escape_ch);
                    if let Some(lc) = char::from_u32(last as u32) {
                        token.content.push(lc);
                    }
                } else if let Some(uc) = char::from_u32(unescaped as u32) {
                    token.content.push(uc);
                }
            } else if self.is_quote_char(c) {
                let lookahead = self.reader.look_ahead()?;
                if self.is_quote_char(lookahead) {
                    // doubled quote — add single quote
                    let next = self.reader.read_char()?;
                    if let Some(qc) = char::from_u32(next as u32) {
                        token.content.push(qc);
                    }
                } else {
                    // end of encapsulated token — consume whitespace until delimiter/EOL/EOF
                    loop {
                        let c2 = self.reader.read_char()?;
                        if self.is_delimiter(c2) {
                            token.token_type = Type::Token;
                            return Ok(());
                        } else if self.is_end_of_file(c2) {
                            token.token_type = Type::Eof;
                            token.is_ready = true;
                            return Ok(());
                        } else if self.read_end_of_line(c2)? {
                            token.token_type = Type::Eorecord;
                            return Ok(());
                        } else if !self.is_whitespace(c2) {
                            return Err(CsvError::ParseError(format!(
                                "(line {}) invalid char between encapsulated token and delimiter",
                                self.get_current_line_number()
                            )));
                        }
                    }
                }
            } else if self.is_end_of_file(c) {
                return Err(CsvError::ParseError(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line
                )));
            } else if let Some(ch) = char::from_u32(c as u32) {
                token.content.push(ch);
            }
        }
    }

    /// Handle an escape sequence. The escape char has just been read.
    /// Returns the unescaped character or END_OF_STREAM if the char after escape is invalid.
    fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read_char()?;
        match ch {
            c if c == 'r' as i32 => Ok(CR as i32),
            c if c == 'n' as i32 => Ok(LF as i32),
            c if c == 't' as i32 => Ok(TAB as i32),
            c if c == 'b' as i32 => Ok(BACKSPACE as i32),
            c if c == 'f' as i32 => Ok(FF as i32),
            c if c == CR as i32 => Ok(c),
            c if c == LF as i32 => Ok(c),
            c if c == FF as i32 => Ok(c),
            c if c == TAB as i32 => Ok(c),
            c if c == BACKSPACE as i32 => Ok(c),
            c if c == END_OF_STREAM => Err(CsvError::ParseError(
                "EOF whilst processing escape sequence".to_string(),
            )),
            c => {
                if self.is_meta_char(c) {
                    Ok(c)
                } else {
                    Ok(END_OF_STREAM)
                }
            }
        }
    }

    /// Greedily accepts \n, \r and \r\n. Returns true if the char is a line terminator.
    /// Silently consumes the LF after CR (\r\n).
    fn read_end_of_line(&mut self, ch: i32) -> Result<bool, CsvError> {
        let mut ch = ch;
        if ch == CR as i32 && self.reader.look_ahead()? == LF as i32 {
            ch = self.reader.read_char()?;
            if self.first_eol.is_none() {
                self.first_eol = Some(crate::constants::CRLF.to_string());
            }
        }
        if self.first_eol.is_none() {
            if ch == LF as i32 {
                self.first_eol = Some(LF.to_string());
            } else if ch == CR as i32 {
                self.first_eol = Some(CR.to_string());
            }
        }
        Ok(ch == LF as i32 || ch == CR as i32)
    }

    fn is_whitespace(&self, ch: i32) -> bool {
        !self.is_delimiter(ch) && char::from_u32(ch as u32).map(|c| c.is_whitespace()).unwrap_or(false)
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
        ch == self.escape as i32
    }

    fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char as i32
    }

    fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start as i32
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.delimiter as i32
            || ch == self.escape as i32
            || ch == self.quote_char as i32
            || ch == self.comment_start as i32
    }
}

fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end().len();
    s.truncate(trimmed_len);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_format::CsvFormat;
    use std::io::Cursor;

    fn make_lexer(input: &str, format: &CsvFormat) -> Lexer<Cursor<Vec<u8>>> {
        let reader = ExtendedBufferedReader::new(Cursor::new(input.as_bytes().to_vec()));
        Lexer::new(format, reader)
    }

    fn next(lexer: &mut Lexer<Cursor<Vec<u8>>>) -> Token {
        let mut token = Token::new();
        lexer.next_token(&mut token).expect("next_token failed");
        token
    }

    // ── Basic delimiter tokens ─────────────────────────────────────────────────

    #[test]
    fn test_simple_token() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("hello,world", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "hello");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "world");
        assert!(t.is_ready);
    }

    #[test]
    fn test_eorecord_on_newline() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("a,b\nc,d", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "a");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eorecord);
        assert_eq!(t.content, "b");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "c");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "d");
    }

    #[test]
    fn test_empty_token_at_delimiter() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer(",b", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "b");
    }

    #[test]
    fn test_empty_input_eof() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
    }

    // ── Quoted / encapsulated tokens ──────────────────────────────────────────

    #[test]
    fn test_quoted_token() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("\"hello\",world", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "hello");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "world");
    }

    #[test]
    fn test_quoted_with_comma_inside() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("\"a,b\",c", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "a,b");
    }

    #[test]
    fn test_doubled_quote_inside_encapsulated() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("\"a\"\"b\"", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "a\"b");
        assert!(t.is_ready);
    }

    #[test]
    fn test_quoted_token_with_newline_inside() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("\"a\nb\"", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "a\nb");
    }

    // ── CRLF / CR / LF EOL variants ──────────────────────────────────────────

    #[test]
    fn test_crlf_eol() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("a\r\nb", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eorecord);
        assert_eq!(t.content, "a");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "b");
    }

    #[test]
    fn test_cr_eol() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("a\rb", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eorecord);
        assert_eq!(t.content, "a");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "b");
    }

    #[test]
    fn test_first_eol_crlf() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("a\r\nb", &fmt);
        next(&mut lex); // trigger eol detection
        assert_eq!(lex.get_first_eol(), Some("\r\n"));
    }

    #[test]
    fn test_first_eol_lf() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("a\nb", &fmt);
        next(&mut lex);
        assert_eq!(lex.get_first_eol(), Some("\n"));
    }

    #[test]
    fn test_first_eol_cr() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("a\rb", &fmt);
        next(&mut lex);
        assert_eq!(lex.get_first_eol(), Some("\r"));
    }

    // ── Escape sequences ─────────────────────────────────────────────────────

    #[test]
    fn test_escape_in_simple_token() {
        let fmt = CsvFormat::informix_unload();
        let mut lex = make_lexer("a\\|b", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "a|b");
    }

    #[test]
    fn test_escape_n_becomes_lf() {
        let fmt = CsvFormat::informix_unload();
        let mut lex = make_lexer("a\\nb", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "a\nb");
    }

    #[test]
    fn test_escape_r_becomes_cr() {
        let fmt = CsvFormat::informix_unload();
        let mut lex = make_lexer("a\\rb", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "a\rb");
    }

    #[test]
    fn test_escape_t_becomes_tab() {
        let fmt = CsvFormat::informix_unload();
        let mut lex = make_lexer("a\\tb", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "a\tb");
    }

    // ── Comment lines ─────────────────────────────────────────────────────────

    #[test]
    fn test_comment_line() {
        let fmt = CsvFormat::default_format()
            .with_comment_marker(Some('#'));
        let mut lex = make_lexer("# this is a comment\na,b", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Comment);
        assert_eq!(t.content, "this is a comment");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "a");
    }

    #[test]
    fn test_comment_not_at_start_of_line() {
        let fmt = CsvFormat::default_format()
            .with_comment_marker(Some('#'));
        // '#' in middle of record is not a comment
        let mut lex = make_lexer("a,#b", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "a");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "#b");
    }

    // ── ignoreSurroundingSpaces ───────────────────────────────────────────────

    #[test]
    fn test_ignore_surrounding_spaces() {
        let fmt = CsvFormat::default_format()
            .with_ignore_surrounding_spaces(true);
        let mut lex = make_lexer("  hello  , world  ", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "hello");

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "world");
    }

    #[test]
    fn test_no_ignore_surrounding_spaces() {
        let fmt = CsvFormat::default_format()
            .with_ignore_surrounding_spaces(false);
        let mut lex = make_lexer("  hello  ", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "  hello  ");
    }

    // ── ignoreEmptyLines ─────────────────────────────────────────────────────

    #[test]
    fn test_ignore_empty_lines() {
        let fmt = CsvFormat::default_format(); // ignore_empty_lines=true
        let mut lex = make_lexer("\n\na,b", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "a");
    }

    #[test]
    fn test_dont_ignore_empty_lines() {
        let fmt = CsvFormat::default_format()
            .with_ignore_empty_lines(false);
        let mut lex = make_lexer("\na", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eorecord);
        assert_eq!(t.content, "");
    }

    // ── Multiple records ─────────────────────────────────────────────────────

    #[test]
    fn test_multiple_records() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("a,b,c\n1,2,3", &fmt);

        let tokens: Vec<(Type, String)> = (0..6).map(|_| {
            let t = next(&mut lex);
            (t.token_type, t.content.clone())
        }).collect();

        assert_eq!(tokens[0], (Type::Token, "a".to_string()));
        assert_eq!(tokens[1], (Type::Token, "b".to_string()));
        assert_eq!(tokens[2], (Type::Eorecord, "c".to_string()));
        assert_eq!(tokens[3], (Type::Token, "1".to_string()));
        assert_eq!(tokens[4], (Type::Token, "2".to_string()));
        assert_eq!(tokens[5], (Type::Eof, "3".to_string()));
    }

    // ── EOL-only input ────────────────────────────────────────────────────────

    #[test]
    fn test_single_lf_is_eof_with_ignore_empty_lines() {
        let fmt = CsvFormat::default_format(); // ignore_empty_lines=true
        let mut lex = make_lexer("\n", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
    }

    // ── close ─────────────────────────────────────────────────────────────────

    #[test]
    fn test_close() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("a", &fmt);
        assert!(!lex.is_closed());
        lex.close();
        assert!(lex.is_closed());
    }

    // ── Escape in encapsulated token ─────────────────────────────────────────

    #[test]
    fn test_escape_in_encapsulated_token() {
        // informix_unload: delimiter=|, escape=\, quote="
        // input: "a\|b" — escape inside encapsulated token, | is a meta char
        let fmt = CsvFormat::informix_unload();
        let mut lex = make_lexer("\"a\\|b\"", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "a|b");
        assert!(t.is_ready);
    }

    // ── EOF in middle of encapsulated token → error ───────────────────────────

    #[test]
    fn test_eof_in_encapsulated_token_is_error() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("\"unclosed", &fmt);
        let mut token = Token::new();
        let result = lex.next_token(&mut token);
        assert!(result.is_err());
    }

    // ── Trailing empty field at EOL ───────────────────────────────────────────

    #[test]
    fn test_trailing_comma_gives_empty_token() {
        let fmt = CsvFormat::default_format();
        let mut lex = make_lexer("a,", &fmt);

        let t = next(&mut lex);
        assert_eq!(t.token_type, Type::Token);
        assert_eq!(t.content, "a");

        let t = next(&mut lex);
        // After the trailing comma, EOF → empty token at EOF
        assert_eq!(t.token_type, Type::Eof);
        assert!(t.is_ready);
    }
}
