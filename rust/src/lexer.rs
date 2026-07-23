use std::io::Read;

use crate::constants::{CR, CRLF, LF, UNDEFINED};
use crate::csv_format::CsvFormat;
use crate::extended_buffered_reader::{ExtendedBufferedReader, EOF};
use crate::token::{Token, TokenType};
use crate::CsvError;

fn null_to_disabled(c: Option<char>) -> i32 {
    c.map_or(UNDEFINED, |ch| ch as i32)
}

/// Lexical analyzer — tokenizes an [`ExtendedBufferedReader`] according to a [`CsvFormat`].
///
/// Produces [`Token`] values (delimiter / EOF / EOL / comment handling, quote + escape
/// processing, ignoreSurroundingSpaces, ignoreEmptyLines, comment marker, multi-char
/// delimiter, record separator).  Mirrors Java's `Lexer` final class.
pub(crate) struct Lexer<R: Read> {
    delimiter: Vec<char>,
    /// Scratch buffer for multi-char delimiter peek: length == delimiter.len() - 1.
    delimiter_buf: Vec<char>,
    /// Scratch buffer for escape-delimiter peek: length == 2 * delimiter.len() - 1.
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
    closed: bool,
}

impl<R: Read> Lexer<R> {
    pub(crate) fn new(format: &CsvFormat, reader: ExtendedBufferedReader<R>) -> Self {
        let delimiter = format.get_delimiter_chars();
        let dlen = delimiter.len();
        let delim_buf_len = if dlen > 0 { dlen - 1 } else { 0 };
        let esc_buf_len = if dlen > 0 { 2 * dlen - 1 } else { 1 };
        Lexer {
            delimiter,
            delimiter_buf: vec!['\0'; delim_buf_len],
            escape_delimiter_buf: vec!['\0'; esc_buf_len],
            escape: null_to_disabled(format.get_escape_character()),
            quote_char: null_to_disabled(format.get_quote_character()),
            comment_start: null_to_disabled(format.get_comment_marker()),
            ignore_surrounding_spaces: format.get_ignore_surrounding_spaces(),
            ignore_empty_lines: format.get_ignore_empty_lines(),
            lenient_eof: format.get_lenient_eof(),
            trailing_data: format.get_trailing_data(),
            reader,
            first_eol: None,
            is_last_token_delimiter: false,
            closed: false,
        }
    }

    /// Closes resources.
    pub(crate) fn close(&mut self) {
        self.closed = true;
    }

    pub(crate) fn get_bytes_read(&self) -> u64 {
        self.reader.get_bytes_read()
    }

    pub(crate) fn get_character_position(&self) -> u64 {
        self.reader.get_position()
    }

    pub(crate) fn get_current_line_number(&self) -> u64 {
        self.reader.get_line_number()
    }

    pub(crate) fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed
    }

    pub(crate) fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    /// Tests whether `ch` and the next chars form the configured delimiter.
    ///
    /// For multi-char delimiters, peeks ahead and, on match, consumes the remaining chars.
    pub(crate) fn is_delimiter(&mut self, ch: i32) -> Result<bool, CsvError> {
        self.is_last_token_delimiter = false;
        if self.delimiter.is_empty() || ch != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Reset peek buffer.
        for c in self.delimiter_buf.iter_mut() {
            *c = '\0';
        }
        self.reader.peek_buf(&mut self.delimiter_buf)?;
        for i in 0..self.delimiter_buf.len() {
            if self.delimiter_buf[i] != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        // Consume the remaining delimiter chars.
        let mut got_eof = false;
        for _ in 0..self.delimiter_buf.len() {
            if self.reader.read()? == EOF {
                got_eof = true;
                break;
            }
        }
        self.is_last_token_delimiter = !got_eof;
        Ok(self.is_last_token_delimiter)
    }

    pub(crate) fn is_end_of_file(&self, ch: i32) -> bool {
        ch == EOF
    }

    pub(crate) fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    /// Tests whether the next chars form an escape-encoded delimiter.
    ///
    /// For delimiter "[|]" and escape '!', returns true for "![!|!]".
    pub(crate) fn is_escape_delimiter(&mut self) -> Result<bool, CsvError> {
        for c in self.escape_delimiter_buf.iter_mut() {
            *c = '\0';
        }
        self.reader.peek_buf(&mut self.escape_delimiter_buf)?;
        if self.escape_delimiter_buf.is_empty()
            || self.escape_delimiter_buf[0] != self.delimiter[0]
        {
            return Ok(false);
        }
        for i in 1..self.delimiter.len() {
            if (self.escape_delimiter_buf[2 * i] as i32) != self.delimiter[i] as i32
                || (self.escape_delimiter_buf[2 * i - 1] as i32) != self.escape
            {
                return Ok(false);
            }
        }
        // Consume all peeked chars.
        let mut got_eof = false;
        for _ in 0..self.escape_delimiter_buf.len() {
            if self.reader.read()? == EOF {
                got_eof = true;
                break;
            }
        }
        Ok(!got_eof)
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    pub(crate) fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    /// Returns true if `ch` represents the start of a line (CR, LF, or UNDEFINED).
    pub(crate) fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    // -------------------------------------------------------------------------
    // Main entry point
    // -------------------------------------------------------------------------

    /// Returns the next token.
    ///
    /// The caller is responsible for initializing (resetting) the `token` before calling.
    pub(crate) fn next_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let mut last_char = self.reader.get_last_char();
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // Empty line detection: skip blank lines when ignoreEmptyLines is set.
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

        // EOF check: if we already consumed EOF, or current char is EOF and we didn't
        // just see a delimiter (which would require a trailing empty token).
        if self.is_end_of_file(last_char)
            || (!self.is_last_token_delimiter && self.is_end_of_file(c))
        {
            token.token_type = TokenType::Eof;
            return Ok(());
        }

        // Comment line.
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line()?;
            match line {
                None => {
                    token.token_type = TokenType::Eof;
                    return Ok(());
                }
                Some(l) => {
                    let comment = l.trim().to_string();
                    token.content.push_str(&comment);
                    token.token_type = TokenType::Comment;
                    return Ok(());
                }
            }
        }

        // Main tokenizing loop.
        while token.token_type == TokenType::Invalid {
            // isDelimiter has a side-effect (consumes extra chars for multi-char delimiters),
            // so we only call it once per character and cache the result in `delimiter`.
            let mut delimiter_match = false;

            // Skip leading whitespace when ignoreSurroundingSpaces is set.
            if self.ignore_surrounding_spaces {
                while (c as u32 <= 0x10FFFF)
                    && char::from_u32(c as u32).map_or(false, |ch| ch.is_whitespace())
                    && !eol
                {
                    if self.is_delimiter(c)? {
                        delimiter_match = true;
                        break;
                    }
                    c = self.reader.read()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if delimiter_match || self.is_delimiter(c)? {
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

    // -------------------------------------------------------------------------
    // Token parsing helpers
    // -------------------------------------------------------------------------

    fn append_next_escaped_character_to_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        if self.is_escape_delimiter()? {
            let delim: String = self.delimiter.iter().collect();
            token.content.push_str(&delim);
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                // unexpected char after escape: emit escape char + last char read
                if let Some(esc_ch) = char::from_u32(self.escape as u32) {
                    token.content.push(esc_ch);
                }
                let last = self.reader.get_last_char();
                if let Some(last_ch) = char::from_u32(last as u32) {
                    token.content.push(last_ch);
                }
            } else if let Some(ch) = char::from_u32(unescaped as u32) {
                token.content.push(ch);
            }
        }
        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        token.is_quoted = true;
        let start_line_number = self.get_current_line_number();
        loop {
            let c = self.reader.read()?;
            if self.is_quote_char(c) {
                let peek_val = self.reader.peek()?;
                if self.is_quote_char(peek_val) {
                    // Doubled quote — emit single quote and continue.
                    let nc = self.reader.read()?;
                    if let Some(ch) = char::from_u32(nc as u32) {
                        token.content.push(ch);
                    }
                } else {
                    // End of encapsulated token — skip optional whitespace until delimiter / EOL / EOF.
                    loop {
                        let nc = self.reader.read()?;
                        if self.is_delimiter(nc)? {
                            token.token_type = TokenType::Token;
                            return Ok(());
                        }
                        if self.is_end_of_file(nc) {
                            token.token_type = TokenType::Eof;
                            token.is_ready = true;
                            return Ok(());
                        }
                        if self.read_end_of_line(nc)? {
                            token.token_type = TokenType::EoRecord;
                            return Ok(());
                        }
                        if self.trailing_data {
                            if let Some(ch) = char::from_u32(nc as u32) {
                                token.content.push(ch);
                            }
                        } else if !char::from_u32(nc as u32).map_or(false, |ch| ch.is_whitespace()) {
                            return Err(CsvError::new(format!(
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
                return Err(CsvError::new(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line_number
                )));
            } else if let Some(ch) = char::from_u32(c as u32) {
                token.content.push(ch);
            }
        }
    }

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
            } else if let Some(c) = char::from_u32(cur as u32) {
                token.content.push(c);
            }
            cur = self.reader.read()?;
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }
        Ok(())
    }

    // -------------------------------------------------------------------------
    // EOL / escape helpers
    // -------------------------------------------------------------------------

    /// Greedily consumes `\r\n` as a single line ending.
    ///
    /// Returns `true` if `ch` is CR or LF.  Also records the first EOL style seen.
    pub(crate) fn read_end_of_line(&mut self, ch: i32) -> Result<bool, CsvError> {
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

    /// Reads the char after an escape and returns the unescaped value.
    ///
    /// Returns `EOF` if the following char is not a recognized escape sequence.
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
            _ if ch == EOF => Err(CsvError::new("EOF while processing escape sequence")),
            _ => {
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    Ok(EOF)
                }
            }
        }
    }
}

fn trim_trailing_spaces(buf: &mut String) {
    let trimmed = buf.trim_end_matches(|c: char| c.is_whitespace());
    let new_len = trimmed.len();
    buf.truncate(new_len);
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_lexer(input: &str, format: &CsvFormat) -> Lexer<Cursor<Vec<u8>>> {
        let reader = ExtendedBufferedReader::new(Cursor::new(input.as_bytes().to_vec()));
        Lexer::new(format, reader)
    }

    fn default_format() -> CsvFormat {
        CsvFormat::default_format()
    }

    fn next(lexer: &mut Lexer<Cursor<Vec<u8>>>) -> Token {
        let mut t = Token::new();
        lexer.next_token(&mut t).expect("next_token failed");
        t
    }

    // -------------------------------------------------------------------------
    // Basic TOKEN / EORECORD / EOF sequences
    // -------------------------------------------------------------------------

    #[test]
    fn single_token() {
        let mut lex = make_lexer("hello", &default_format());
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "hello");
        assert!(t.is_ready);
    }

    #[test]
    fn two_tokens_on_one_line() {
        let mut lex = make_lexer("a,b", &default_format());
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");

        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "b");
    }

    #[test]
    fn two_records() {
        let mut lex = make_lexer("a,b\nc,d", &default_format());
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");

        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::EoRecord);
        assert_eq!(t2.content, "b");

        let t3 = next(&mut lex);
        assert_eq!(t3.token_type, TokenType::Token);
        assert_eq!(t3.content, "c");

        let t4 = next(&mut lex);
        assert_eq!(t4.token_type, TokenType::Eof);
        assert_eq!(t4.content, "d");
    }

    #[test]
    fn empty_input_returns_eof() {
        let mut lex = make_lexer("", &default_format());
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert!(!t.is_ready);
    }

    #[test]
    fn empty_token_between_delimiters() {
        let mut lex = make_lexer("a,,b", &default_format());
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");

        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::Token);
        assert_eq!(t2.content, "");

        let t3 = next(&mut lex);
        assert_eq!(t3.token_type, TokenType::Eof);
        assert_eq!(t3.content, "b");
    }

    #[test]
    fn trailing_delimiter_produces_empty_token() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .get()
            .unwrap();
        let mut lex = make_lexer("a,", &fmt);
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");

        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "");
        assert!(t2.is_ready);
    }

    // -------------------------------------------------------------------------
    // Quoted tokens
    // -------------------------------------------------------------------------

    #[test]
    fn quoted_token() {
        let mut lex = make_lexer("\"hello\"", &default_format());
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "hello");
        assert!(t.is_quoted);
    }

    #[test]
    fn quoted_token_with_comma_inside() {
        let mut lex = make_lexer("\"a,b\"", &default_format());
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "a,b");
        assert!(t.is_quoted);
    }

    #[test]
    fn doubled_quote_in_quoted_token() {
        let mut lex = make_lexer("\"a\"\"b\"", &default_format());
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "a\"b");
        assert!(t.is_quoted);
    }

    #[test]
    fn quoted_token_followed_by_delimiter() {
        let mut lex = make_lexer("\"a\",b", &default_format());
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");

        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "b");
    }

    #[test]
    fn quoted_token_with_newline_inside() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .get()
            .unwrap();
        let mut lex = make_lexer("\"a\nb\"", &fmt);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "a\nb");
        assert!(t.is_quoted);
    }

    // -------------------------------------------------------------------------
    // Escape sequences
    // -------------------------------------------------------------------------

    #[test]
    fn escape_sequence_backslash_n() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_escape_char('\\')
            .get()
            .unwrap();
        let mut lex = make_lexer("a\\nb", &fmt);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "a\nb");
    }

    #[test]
    fn escape_sequence_backslash_r() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_escape_char('\\')
            .get()
            .unwrap();
        let mut lex = make_lexer("a\\rb", &fmt);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "a\rb");
    }

    #[test]
    fn escape_sequence_backslash_t() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_escape_char('\\')
            .get()
            .unwrap();
        let mut lex = make_lexer("a\\tb", &fmt);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "a\tb");
    }

    #[test]
    fn escape_meta_char_quote() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_escape_char('\\')
            .get()
            .unwrap();
        let mut lex = make_lexer("a\\\"b", &fmt);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert_eq!(t.content, "a\"b");
    }

    // -------------------------------------------------------------------------
    // Comment lines
    // -------------------------------------------------------------------------

    #[test]
    fn comment_line() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_comment_marker_char('#')
            .set_ignore_empty_lines(false)
            .get()
            .unwrap();
        let mut lex = make_lexer("#this is a comment\na,b", &fmt);
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Comment);
        assert_eq!(t1.content, "this is a comment");

        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::Token);
        assert_eq!(t2.content, "a");
    }

    // -------------------------------------------------------------------------
    // ignoreSurroundingSpaces
    // -------------------------------------------------------------------------

    #[test]
    fn ignore_surrounding_spaces_trims_simple_token() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_ignore_surrounding_spaces(true)
            .get()
            .unwrap();
        let mut lex = make_lexer("  hello  ,world", &fmt);
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "hello");

        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "world");
    }

    // -------------------------------------------------------------------------
    // ignoreEmptyLines
    // -------------------------------------------------------------------------

    #[test]
    fn ignore_empty_lines_skips_blank_lines() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_ignore_empty_lines(true)
            .get()
            .unwrap();
        let mut lex = make_lexer("\n\na,b", &fmt);
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::Token);
        assert_eq!(t1.content, "a");
    }

    #[test]
    fn not_ignoring_empty_lines_returns_eorecord() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .get()
            .unwrap();
        let mut lex = make_lexer("\na,b", &fmt);
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::EoRecord);
        assert_eq!(t1.content, "");
    }

    // -------------------------------------------------------------------------
    // CRLF line endings
    // -------------------------------------------------------------------------

    #[test]
    fn crlf_produces_eorecord() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .get()
            .unwrap();
        let mut lex = make_lexer("a\r\nb", &fmt);
        let t1 = next(&mut lex);
        assert_eq!(t1.token_type, TokenType::EoRecord);
        assert_eq!(t1.content, "a");

        let t2 = next(&mut lex);
        assert_eq!(t2.token_type, TokenType::Eof);
        assert_eq!(t2.content, "b");
    }

    #[test]
    fn first_eol_detected_as_lf() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .get()
            .unwrap();
        let mut lex = make_lexer("a\nb", &fmt);
        next(&mut lex); // consume first token, which triggers readEndOfLine
        assert_eq!(lex.get_first_eol(), Some("\n"));
    }

    #[test]
    fn first_eol_detected_as_crlf() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .get()
            .unwrap();
        let mut lex = make_lexer("a\r\nb", &fmt);
        next(&mut lex);
        assert_eq!(lex.get_first_eol(), Some("\r\n"));
    }

    // -------------------------------------------------------------------------
    // Position / line tracking
    // -------------------------------------------------------------------------

    #[test]
    fn get_current_line_number_increments() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_ignore_empty_lines(false)
            .get()
            .unwrap();
        let mut lex = make_lexer("a\nb\nc", &fmt);
        next(&mut lex); // "a" EORECORD
        next(&mut lex); // "b" EORECORD
        let line = lex.get_current_line_number();
        assert!(line >= 2);
    }

    // -------------------------------------------------------------------------
    // lenientEof
    // -------------------------------------------------------------------------

    #[test]
    fn lenient_eof_in_quoted_token() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_lenient_eof(true)
            .get()
            .unwrap();
        // Unclosed quote — lenient mode should return EOF with ready=true.
        let mut lex = make_lexer("\"unclosed", &fmt);
        let t = next(&mut lex);
        assert_eq!(t.token_type, TokenType::Eof);
        assert!(t.is_ready);
    }

    #[test]
    fn strict_eof_in_quoted_token_returns_error() {
        let fmt = CsvFormat::default_format()
            .builder()
            .set_lenient_eof(false)
            .get()
            .unwrap();
        let mut lex = make_lexer("\"unclosed", &fmt);
        let mut t = Token::new();
        let result = lex.next_token(&mut t);
        assert!(result.is_err());
    }

    // -------------------------------------------------------------------------
    // is_closed / close
    // -------------------------------------------------------------------------

    #[test]
    fn is_closed_initially_false() {
        let lex = make_lexer("a", &default_format());
        assert!(!lex.is_closed());
    }

    #[test]
    fn close_sets_is_closed() {
        let mut lex = make_lexer("a", &default_format());
        lex.close();
        assert!(lex.is_closed());
    }

    // -------------------------------------------------------------------------
    // trim_trailing_spaces helper
    // -------------------------------------------------------------------------

    #[test]
    fn trim_trailing_spaces_removes_trailing() {
        let mut s = String::from("hello   ");
        trim_trailing_spaces(&mut s);
        assert_eq!(s, "hello");
    }

    #[test]
    fn trim_trailing_spaces_noop_when_no_trailing() {
        let mut s = String::from("hello");
        trim_trailing_spaces(&mut s);
        assert_eq!(s, "hello");
    }

    // -------------------------------------------------------------------------
    // null_to_disabled helper
    // -------------------------------------------------------------------------

    #[test]
    fn null_to_disabled_none_gives_undefined() {
        assert_eq!(null_to_disabled(None), UNDEFINED);
    }

    #[test]
    fn null_to_disabled_some_gives_char_as_i32() {
        assert_eq!(null_to_disabled(Some(',')), ',' as i32);
    }

    // -------------------------------------------------------------------------
    // Tab-delimited
    // -------------------------------------------------------------------------

    #[test]
    fn tab_delimiter_format() {
        let fmt = CsvFormat::tdf();
        let mut lex = make_lexer("a\tb\tc", &fmt);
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

    // -------------------------------------------------------------------------
    // Multi-value record
    // -------------------------------------------------------------------------

    #[test]
    fn multi_value_multi_record() {
        let mut lex = make_lexer("1,2,3\n4,5,6", &default_format());
        let types: Vec<TokenType> = (0..6).map(|_| next(&mut lex).token_type).collect();
        assert_eq!(
            types,
            vec![
                TokenType::Token,
                TokenType::Token,
                TokenType::EoRecord,
                TokenType::Token,
                TokenType::Token,
                TokenType::Eof
            ]
        );
    }
}
