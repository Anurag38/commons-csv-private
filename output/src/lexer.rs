use std::io::Read;

use crate::constants::{self, BACKSPACE, CR, FF, LF, TAB};
use crate::error::{CsvError, CsvResult};
use crate::format::CsvFormat;
use crate::reader::{ExtendedBufferedReader, EOF};
use crate::token::{Token, TokenType};

// ── helpers ──────────────────────────────────────────────────────────────────

/// Mirrors Java `Character.isWhitespace(char)`.
///
/// Java considers \t \n \x0B \f \r \x1C–\x1F   whitespace, but NOT
/// non-breaking space ( ).  Rust's `char::is_whitespace()` includes more
/// Unicode whitespace.  In practice the CSV control characters are all ASCII so
/// the difference is negligible; we replicate Java's ASCII set exactly here.
#[inline]
fn java_is_whitespace(c: char) -> bool {
    matches!(c,
        '\t' | '\n' | '\x0B' | '\x0C' | '\r'
        | '\x1C' | '\x1D' | '\x1E' | '\x1F'
        | ' '
    )
}

// ── Lexer struct ──────────────────────────────────────────────────────────────

/// Lexical analyzer.  Ported from `Lexer.java`.
pub struct Lexer<R: Read> {
    pub(crate) reader: ExtendedBufferedReader<R>,

    // Cached config (derived once from CsvFormat at construction)
    delimiter: Vec<char>,
    /// escape char as i32, or `constants::UNDEFINED` when disabled.
    escape: i32,
    /// quote char as i32, or `constants::UNDEFINED` when disabled.
    quote_char: i32,
    /// comment-start char as i32, or `constants::UNDEFINED` when disabled.
    comment_start: i32,

    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,

    /// The first end-of-line sequence encountered (lazy, mirrors Java field).
    first_eol: Option<String>,

    /// True when the most recent `is_delimiter()` call matched (and consumed the
    /// trailing bytes of a multi-character delimiter).
    is_last_token_delimiter: bool,
}

impl<R: Read> Lexer<R> {
    /// Create a new `Lexer` for `reader` using the settings from `format`.
    pub fn new(reader: ExtendedBufferedReader<R>, format: CsvFormat) -> Self {
        let delimiter: Vec<char> = format.get_delimiter_char_array();
        let escape = null_to_disabled(format.get_escape_character());
        let quote_char = null_to_disabled(format.get_quote_character());
        let comment_start = null_to_disabled(format.get_comment_marker());
        let ignore_surrounding_spaces = format.get_ignore_surrounding_spaces();
        let ignore_empty_lines = format.get_ignore_empty_lines();
        let lenient_eof = format.get_lenient_eof();
        let trailing_data = format.get_trailing_data();

        Lexer {
            reader,
            delimiter,
            escape,
            quote_char,
            comment_start,
            ignore_surrounding_spaces,
            ignore_empty_lines,
            lenient_eof,
            trailing_data,
            first_eol: None,
            is_last_token_delimiter: false,
        }
    }

    // ── public accessors ──────────────────────────────────────────────────────

    /// Returns the current (1-based) line number from the underlying reader.
    pub fn current_line_number(&self) -> i64 {
        self.reader.current_line_number()
    }

    /// Returns the current character position from the underlying reader.
    pub fn character_position(&self) -> i64 {
        self.reader.position()
    }

    /// Returns the bytes read from the underlying reader (always 0; byte
    /// tracking is out of scope for this port).
    pub fn get_bytes_read(&self) -> i64 {
        self.reader.get_bytes_read()
    }

    /// Returns the first end-of-line sequence seen in this stream, or `None`
    /// if no line terminator has been encountered yet.
    pub fn first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Returns `true` if the stream has been exhausted (last char is EOF).
    pub fn is_closed(&self) -> bool {
        self.reader.last_char() == EOF
    }

    // ── classifier predicates ─────────────────────────────────────────────────

    #[inline]
    fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    /// Tests whether `ch` (plus subsequent characters) constitutes the
    /// configured delimiter.  For multi-character delimiters, this method
    /// consumes the trailing characters from the reader as a side-effect
    /// (mirrors Java `isDelimiter`).
    fn is_delimiter(&mut self, ch: i32) -> CsvResult<bool> {
        self.is_last_token_delimiter = false;
        if self.delimiter.is_empty() || ch as i32 != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Multi-char delimiter: peek at the next (delimiter.len()-1) characters.
        let needed = self.delimiter.len() - 1;
        let peeked = self.reader.peek_n(needed)?;
        if peeked.len() < needed {
            return Ok(false);
        }
        for (i, &pc) in peeked.iter().enumerate() {
            if pc != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        // Consume the trailing delimiter chars.
        let mut buf = vec!['\0'; needed];
        let count = self.reader.read_buf(&mut buf, 0, needed)?;
        self.is_last_token_delimiter = count != EOF;
        Ok(self.is_last_token_delimiter)
    }

    #[inline]
    fn is_end_of_file(&self, ch: i32) -> bool {
        ch == EOF
    }

    #[inline]
    fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    /// Tests whether the next characters form an escape-delimiter sequence.
    ///
    /// For delimiter `[|]` and escape `!`, this returns `true` when the input
    /// (after the already-consumed `!`) contains `[!|!]`.
    /// Consumes those characters as a side-effect when matched.
    fn is_escape_delimiter(&mut self) -> CsvResult<bool> {
        let needed = 2 * self.delimiter.len() - 1;
        if needed == 0 {
            return Ok(false);
        }
        let peeked = self.reader.peek_n(needed)?;
        if peeked.len() < needed {
            return Ok(false);
        }
        // peeked[0] must equal delimiter[0]
        if peeked[0] != self.delimiter[0] {
            return Ok(false);
        }
        // For i = 1..delimiter.len():
        //   peeked[2*i-1] == escape  AND  peeked[2*i] == delimiter[i]
        for i in 1..self.delimiter.len() {
            if peeked[2 * i - 1] as i32 != self.escape {
                return Ok(false);
            }
            if peeked[2 * i] != self.delimiter[i] {
                return Ok(false);
            }
        }
        // Consume.
        let mut buf = vec!['\0'; needed];
        let count = self.reader.read_buf(&mut buf, 0, needed)?;
        Ok(count != EOF)
    }

    #[inline]
    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    #[inline]
    fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    #[inline]
    fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == constants::UNDEFINED
    }

    // ── readEndOfLine ─────────────────────────────────────────────────────────

    /// Greedily accepts `\n`, `\r`, and `\r\n`.
    /// Consumes the `\n` when following a `\r` (CRLF collapse).
    /// Records the first end-of-line sequence seen.
    /// Returns `true` if `ch` is a line terminator.
    fn read_end_of_line(&mut self, ch: i32) -> CsvResult<bool> {
        let mut cur = ch;
        if cur == CR as i32 && self.reader.peek()? == LF as i32 {
            cur = self.reader.read()?;
            if self.first_eol.is_none() {
                self.first_eol = Some(constants::CRLF.to_string());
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

    // ── readEscape ────────────────────────────────────────────────────────────

    /// Handle an escape sequence.  The escape character has already been read.
    ///
    /// Returns the unescaped character as `i32`, or `EOF` when the character
    /// following the escape is not a recognised escape sequence (the raw char
    /// remains available via `reader.last_char()`).
    ///
    /// # Errors
    /// Returns `CsvError::Csv` when EOF is encountered mid-escape.
    fn read_escape(&mut self) -> CsvResult<i32> {
        let ch = self.reader.read()?;
        match ch {
            _ if ch == 'r' as i32  => Ok(CR as i32),
            _ if ch == 'n' as i32  => Ok(LF as i32),
            _ if ch == 't' as i32  => Ok(TAB as i32),
            _ if ch == 'b' as i32  => Ok(BACKSPACE as i32),
            _ if ch == 'f' as i32  => Ok(FF as i32),
            _ if ch == CR as i32
                || ch == LF as i32
                || ch == FF as i32
                || ch == TAB as i32
                || ch == BACKSPACE as i32 => Ok(ch),
            _ if ch == EOF => Err(CsvError::Csv("EOF while processing escape sequence".to_string())),
            _ => {
                // meta chars pass through literally; others → EOF sentinel
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    Ok(EOF) // unexpected char; caller uses reader.last_char()
                }
            }
        }
    }

    // ── appendNextEscapedCharacterToToken ─────────────────────────────────────

    fn append_next_escaped_character_to_token(&mut self, token: &mut Token) -> CsvResult<()> {
        if self.is_escape_delimiter()? {
            for &dc in &self.delimiter {
                token.content.push(dc);
            }
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                // Unexpected char after escape — emit escape + the raw char.
                let esc_ch = char::from_u32(self.escape as u32).unwrap_or('\0');
                let last = char::from_u32(self.reader.last_char() as u32).unwrap_or('\0');
                token.content.push(esc_ch);
                token.content.push(last);
            } else {
                let c = char::from_u32(unescaped as u32).unwrap_or('\0');
                token.content.push(c);
            }
        }
        Ok(())
    }

    // ── trimTrailingSpaces ────────────────────────────────────────────────────

    fn trim_trailing_spaces(content: &mut String) {
        let trimmed_len = content
            .chars()
            .rev()
            .position(|c| !java_is_whitespace(c))
            .map(|trailing| content.chars().count() - trailing)
            .unwrap_or(0);
        // Reconstruct if needed.
        let byte_len: usize = content
            .char_indices()
            .nth(trimmed_len)
            .map(|(i, _)| i)
            .unwrap_or(content.len());
        content.truncate(byte_len);
    }

    // ── parseSimpleToken ──────────────────────────────────────────────────────

    fn parse_simple_token(&mut self, token: &mut Token, ch: i32) -> CsvResult<()> {
        let mut cur = ch;
        loop {
            if self.read_end_of_line(cur)? {
                token.token_type = TokenType::EORECORD;
                break;
            }
            if self.is_end_of_file(cur) {
                token.token_type = TokenType::EOF;
                token.is_ready = true; // there is data at EOF
                break;
            }
            if self.is_delimiter(cur)? {
                token.token_type = TokenType::TOKEN;
                break;
            }
            if self.is_escape(cur) {
                self.append_next_escaped_character_to_token(token)?;
            } else {
                let c = char::from_u32(cur as u32).unwrap_or('\0');
                token.content.push(c);
            }
            cur = self.reader.read()?;
        }

        if self.ignore_surrounding_spaces {
            Self::trim_trailing_spaces(&mut token.content);
        }
        Ok(())
    }

    // ── parseEncapsulatedToken ────────────────────────────────────────────────

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> CsvResult<()> {
        token.is_quoted = true;
        let start_line_number = self.current_line_number();

        loop {
            let c = self.reader.read()?;
            if self.is_quote_char(c) {
                let next_peek = self.reader.peek()?;
                if self.is_quote_char(next_peek) {
                    // Doubled quote → single quote in output.
                    let c2 = self.reader.read()?;
                    let ch = char::from_u32(c2 as u32).unwrap_or('\0');
                    token.content.push(ch);
                } else {
                    // Closing quote reached; skip whitespace until delimiter/EOL/EOF.
                    loop {
                        let c2 = self.reader.read()?;
                        if self.is_delimiter(c2)? {
                            token.token_type = TokenType::TOKEN;
                            return Ok(());
                        }
                        if self.is_end_of_file(c2) {
                            token.token_type = TokenType::EOF;
                            token.is_ready = true;
                            return Ok(());
                        }
                        if self.read_end_of_line(c2)? {
                            token.token_type = TokenType::EORECORD;
                            return Ok(());
                        }
                        if self.trailing_data {
                            let ch = char::from_u32(c2 as u32).unwrap_or('\0');
                            token.content.push(ch);
                        } else {
                            let ch = char::from_u32(c2 as u32).unwrap_or('\0');
                            if !java_is_whitespace(ch) {
                                return Err(CsvError::Csv(format!(
                                    "Invalid character between encapsulated token and delimiter \
                                     at line: {}, position: {}",
                                    self.current_line_number(),
                                    self.character_position()
                                )));
                            }
                        }
                    }
                }
            } else if self.is_escape(c) {
                self.append_next_escaped_character_to_token(token)?;
            } else if self.is_end_of_file(c) {
                if self.lenient_eof {
                    token.token_type = TokenType::EOF;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(CsvError::Csv(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line_number
                )));
            } else {
                let ch = char::from_u32(c as u32).unwrap_or('\0');
                token.content.push(ch);
            }
        }
    }

    // ── nextToken ─────────────────────────────────────────────────────────────

    /// Returns the next token.
    ///
    /// Reuses the provided `token` (caller must call `token.reset()` before
    /// each call).  Populates `token.token_type` (and content / flags) in place.
    pub fn next_token(&mut self, token: &mut Token) -> CsvResult<()> {
        // Get the last read char (needed for empty-line detection).
        let mut last_char = self.reader.last_char();
        // Read the next char and check for EOL.
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // Skip empty lines when configured.
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = TokenType::EOF;
                    return Ok(());
                }
            }
        }

        // EOF detection.
        if self.is_end_of_file(last_char)
            || (!self.is_last_token_delimiter && self.is_end_of_file(c))
        {
            token.token_type = TokenType::EOF;
            return Ok(());
        }

        // Comment line.
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line()?;
            match line {
                None => {
                    token.token_type = TokenType::EOF;
                    return Ok(());
                }
                Some(line) => {
                    let comment = java_trim(&line);
                    token.content.push_str(comment);
                    token.token_type = TokenType::COMMENT;
                    return Ok(());
                }
            }
        }

        // Main dispatch loop.
        while token.token_type == TokenType::INVALID {
            // Note: is_delimiter() consumes trailing bytes of multi-char delimiters
            // as a side-effect; it must be evaluated AT MOST ONCE per character.
            let mut delimiter_matched = false;

            // Skip leading whitespace when configured (Java: while isWhitespace && !eol).
            if self.ignore_surrounding_spaces {
                while java_is_whitespace(char::from_u32(c as u32).unwrap_or('\0')) && !eol {
                    if self.is_delimiter(c)? {
                        delimiter_matched = true;
                        break;
                    }
                    c = self.reader.read()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if delimiter_matched || self.is_delimiter(c)? {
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
}

// ── helpers ───────────────────────────────────────────────────────────────────

/// Returns `UNDEFINED` when `c` is `None`, otherwise the char code-point as i32.
fn null_to_disabled(c: Option<char>) -> i32 {
    match c {
        None => constants::UNDEFINED,
        Some(ch) => ch as i32,
    }
}

/// Java `String.trim()`: strips chars with code-point ≤ U+0020 from both ends.
fn java_trim(s: &str) -> &str {
    let bytes = s.as_bytes();
    let start = bytes.iter().position(|&b| b > b' ').unwrap_or(bytes.len());
    let end = bytes.iter().rposition(|&b| b > b' ').map(|i| i + 1).unwrap_or(0);
    if start >= end { "" } else { &s[start..end] }
}

impl<R: Read> Drop for Lexer<R> {
    fn drop(&mut self) {
        // reader drop handles cleanup
    }
}

// =============================================================================
// Unit tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::predefined::csv_format_default;
    use crate::reader::ExtendedBufferedReader;

    fn make_lexer(input: &str) -> Lexer<std::io::Cursor<Vec<u8>>> {
        let reader = ExtendedBufferedReader::new(std::io::Cursor::new(input.as_bytes().to_vec()));
        Lexer::new(reader, csv_format_default())
    }

    fn make_lexer_fmt(input: &str, fmt: CsvFormat) -> Lexer<std::io::Cursor<Vec<u8>>> {
        let reader = ExtendedBufferedReader::new(std::io::Cursor::new(input.as_bytes().to_vec()));
        Lexer::new(reader, fmt)
    }

    fn next(lex: &mut Lexer<std::io::Cursor<Vec<u8>>>) -> (TokenType, String) {
        let mut tok = Token::new();
        lex.next_token(&mut tok).unwrap();
        (tok.token_type, tok.content)
    }

    #[test]
    fn test_empty_input_eof() {
        let mut lex = make_lexer("");
        let (tt, _) = next(&mut lex);
        assert_eq!(tt, TokenType::EOF);
    }

    #[test]
    fn test_single_token() {
        let mut lex = make_lexer("hello");
        let (tt, content) = next(&mut lex);
        assert_eq!(tt, TokenType::EOF);
        assert_eq!(content, "hello");
    }

    #[test]
    fn test_two_tokens_on_one_line() {
        let mut lex = make_lexer("a,b");
        let (tt1, c1) = next(&mut lex);
        assert_eq!(tt1, TokenType::TOKEN);
        assert_eq!(c1, "a");
        let (tt2, c2) = next(&mut lex);
        assert_eq!(tt2, TokenType::EOF);
        assert_eq!(c2, "b");
    }

    #[test]
    fn test_eorecord_on_newline() {
        let mut lex = make_lexer("a,b\nc,d");
        let (tt1, c1) = next(&mut lex);
        assert_eq!(tt1, TokenType::TOKEN);
        assert_eq!(c1, "a");
        let (tt2, c2) = next(&mut lex);
        assert_eq!(tt2, TokenType::EORECORD);
        assert_eq!(c2, "b");
        let (tt3, c3) = next(&mut lex);
        assert_eq!(tt3, TokenType::TOKEN);
        assert_eq!(c3, "c");
    }

    #[test]
    fn test_quoted_token() {
        let mut lex = make_lexer("\"hello\"");
        let mut tok = Token::new();
        lex.next_token(&mut tok).unwrap();
        assert_eq!(tok.token_type, TokenType::EOF);
        assert_eq!(tok.content, "hello");
        assert!(tok.is_quoted);
    }

    #[test]
    fn test_doubled_quote_inside() {
        let mut lex = make_lexer("\"he\"\"llo\"");
        let mut tok = Token::new();
        lex.next_token(&mut tok).unwrap();
        assert_eq!(tok.content, "he\"llo");
    }

    #[test]
    fn test_comment_line() {
        use crate::format::CsvFormatBuilder;
        let fmt = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_comment_marker(Some('#'))
            .set_ignore_empty_lines(true)
            .build()
            .unwrap();
        let mut lex = make_lexer_fmt("# this is a comment\nhello", fmt);
        let (tt, content) = next(&mut lex);
        assert_eq!(tt, TokenType::COMMENT);
        assert_eq!(content, "this is a comment");
        let (tt2, c2) = next(&mut lex);
        assert_eq!(tt2, TokenType::EOF);
        assert_eq!(c2, "hello");
    }

    #[test]
    fn test_ignore_empty_lines() {
        use crate::format::CsvFormatBuilder;
        let fmt = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_ignore_empty_lines(true)
            .build()
            .unwrap();
        let mut lex = make_lexer_fmt("\n\nhello", fmt);
        let (tt, content) = next(&mut lex);
        assert_eq!(tt, TokenType::EOF);
        assert_eq!(content, "hello");
    }

    #[test]
    fn test_ignore_surrounding_spaces() {
        use crate::format::CsvFormatBuilder;
        let fmt = CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_ignore_surrounding_spaces(true)
            .build()
            .unwrap();
        let mut lex = make_lexer_fmt("  hello  ,  world  ", fmt);
        let (tt1, c1) = next(&mut lex);
        assert_eq!(tt1, TokenType::TOKEN);
        assert_eq!(c1, "hello");
        let (tt2, c2) = next(&mut lex);
        assert_eq!(tt2, TokenType::EOF);
        assert_eq!(c2, "world");
    }

    #[test]
    fn test_crlf_eorecord() {
        let mut lex = make_lexer("a\r\nb");
        let (tt1, _) = next(&mut lex);
        assert_eq!(tt1, TokenType::EORECORD);
        let (tt2, c2) = next(&mut lex);
        assert_eq!(tt2, TokenType::EOF);
        assert_eq!(c2, "b");
    }
}
