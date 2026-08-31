//! CSV Lexer — faithful port of Lexer.java (Apache Commons CSV).
//!
//! Tokenises a character stream into TOKEN / EORECORD / EOF / COMMENT / INVALID
//! tokens exactly as the Java reference implementation does.

use std::io::Read;

use crate::constants::{BACKSPACE, CR, CRLF, FF, LF, TAB, UNDEFINED};
use crate::error::CsvError;
use crate::format::CsvFormat;
use crate::reader::{ExtendedBufferedReader, EOF};
use crate::token::{Token, TokenType};

// ─── Lexer ────────────────────────────────────────────────────────────────────

/// Lexical analyser (mirrors `Lexer.java`).
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    /// Delimiter as a char slice (may be multi-char).
    delimiter: Vec<char>,
    /// Lookahead buffer for `is_delimiter` (len = delimiter.len() - 1).
    delimiter_buf: Vec<char>,
    /// Lookahead buffer for `is_escape_delimiter` (len = 2*delimiter.len() - 1).
    escape_delimiter_buf: Vec<char>,
    /// Escape character as i32 (UNDEFINED if not set).
    escape: i32,
    /// Quote character as i32 (UNDEFINED if not set).
    quote_char: i32,
    /// Comment-start character as i32 (UNDEFINED if not set).
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
    /// The first end-of-line sequence encountered (CR / LF / CRLF).
    first_eol: Option<String>,
    /// Set by `is_delimiter` — true iff the last matched delimiter was fully consumed.
    is_last_token_delimiter: bool,
    /// Precomputed set of byte values that stop bulk ASCII reads in parse_simple_token.
    /// Contains: CR, LF, delimiter[0] (if single ASCII), escape (if ASCII), quote (if ASCII),
    /// any byte >= 128 (handled by the bulk reader itself).
    bulk_stop_bytes: Vec<u8>,
}

impl<R: Read> Lexer<R> {
    // ── Constructor ───────────────────────────────────────────────────────────

    /// Creates a new Lexer for the given format and reader.
    pub fn new(format: CsvFormat, reader: ExtendedBufferedReader<R>) -> Self {
        let delimiter: Vec<char> = format.delimiter_string().chars().collect();
        let dlen = delimiter.len();
        let escape = format
            .escape_character()
            .map(|c| c as i32)
            .unwrap_or(UNDEFINED);
        let quote_char = format
            .quote_character()
            .map(|c| c as i32)
            .unwrap_or(UNDEFINED);
        let comment_start = format
            .comment_marker()
            .map(|c| c as i32)
            .unwrap_or(UNDEFINED);
        // delimiter_buf: dlen-1 slots (0 when dlen==1, safe)
        let delimiter_buf = vec!['\0'; if dlen > 1 { dlen - 1 } else { 0 }];
        // escape_delimiter_buf: 2*dlen-1 slots
        let escape_delimiter_buf = vec!['\0'; if dlen > 0 { 2 * dlen - 1 } else { 0 }];
        // Precompute bulk stop bytes: CR, LF, and single-byte special chars
        let mut bulk_stop: Vec<u8> = vec![CR as u8, LF as u8];
        if dlen >= 1 {
            let d = delimiter[0] as u32;
            if d < 128 { bulk_stop.push(d as u8); }
        }
        if escape != UNDEFINED && escape >= 0 && escape < 128 {
            bulk_stop.push(escape as u8);
        }
        if quote_char != UNDEFINED && quote_char >= 0 && quote_char < 128 {
            bulk_stop.push(quote_char as u8);
        }
        if comment_start != UNDEFINED && comment_start >= 0 && comment_start < 128 {
            bulk_stop.push(comment_start as u8);
        }
        bulk_stop.sort_unstable();
        bulk_stop.dedup();
        Lexer {
            reader,
            delimiter,
            delimiter_buf,
            escape_delimiter_buf,
            escape,
            quote_char,
            comment_start,
            ignore_surrounding_spaces: format.ignore_surrounding_spaces(),
            ignore_empty_lines: format.ignore_empty_lines(),
            lenient_eof: format.lenient_eof(),
            trailing_data: format.trailing_data(),
            first_eol: None,
            is_last_token_delimiter: false,
            bulk_stop_bytes: bulk_stop,
        }
    }

    // ── Accessors ─────────────────────────────────────────────────────────────

    /// Current (1-based) line number.
    pub fn current_line_number(&self) -> u64 {
        self.reader.line_number()
    }

    /// Character position in the stream.
    pub fn character_position(&self) -> u64 {
        self.reader.position()
    }

    /// Bytes read from the stream.
    pub fn byte_position(&self) -> u64 {
        self.reader.bytes_read()
    }

    /// Returns the first end-of-line sequence seen ("\\r", "\\n", or "\\r\\n").
    pub fn first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Always false for now (no explicit close tracking).
    pub fn is_closed(&self) -> bool {
        false
    }

    // ── Character classification ──────────────────────────────────────────────

    #[inline]
    fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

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

    /// `true` when `ch` is a line-start character (LF / CR / UNDEFINED).
    #[inline]
    fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    #[inline]
    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    // ── Delimiter detection (with lookahead consumption) ──────────────────────

    /// Returns `true` if `ch` begins a delimiter sequence, consuming the rest
    /// of the delimiter from the reader when it does.
    ///
    /// Sets `self.is_last_token_delimiter` accordingly.
    #[inline]
    fn is_delimiter(&mut self, ch: i32) -> Result<bool, CsvError> {
        self.is_last_token_delimiter = false;
        if self.delimiter.is_empty() || ch != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Fill with sentinel so short-stream positions fail cleanly.
        for b in self.delimiter_buf.iter_mut() {
            *b = '\0';
        }
        self.reader.peek_buf(&mut self.delimiter_buf)?;
        for i in 0..self.delimiter_buf.len() {
            if self.delimiter_buf[i] != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        // All tail chars matched — consume them.
        let count = self.reader.read_buf(&mut self.delimiter_buf)?;
        // read_buf returns 0 at EOF (= Java's EOF = -1 sentinel)
        self.is_last_token_delimiter = count != 0;
        Ok(self.is_last_token_delimiter)
    }

    /// Returns `true` if the reader currently sits at an escape-encoded delimiter
    /// (`escape delimiter[0] escape delimiter[1] …`) and consumes it if so.
    fn is_escape_delimiter(&mut self) -> Result<bool, CsvError> {
        if self.escape_delimiter_buf.is_empty() {
            return Ok(false);
        }
        for b in self.escape_delimiter_buf.iter_mut() {
            *b = '\0';
        }
        self.reader.peek_buf(&mut self.escape_delimiter_buf)?;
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
        // All matched — consume them.
        let count = self.reader.read_buf(&mut self.escape_delimiter_buf)?;
        Ok(count != 0)
    }

    // ── End-of-line detection ─────────────────────────────────────────────────

    /// Returns `true` if `ch` is CR or LF.  For CRLF, greedily consumes the LF.
    /// Records the first EOL sequence seen.
    #[inline]
    fn read_end_of_line(&mut self, ch: i32) -> Result<bool, CsvError> {
        // Fast path for ASCII non-line chars (most common case)
        if ch != CR as i32 && ch != LF as i32 {
            return Ok(false);
        }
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
        Ok(true)
    }

    // ── Escape handling ───────────────────────────────────────────────────────

    /// Reads and maps one escape sequence from the reader.
    ///
    /// Returns the decoded character, or `EOF` when the character following the
    /// escape is not a recognised sequence (caller should emit it literally).
    /// Returns `Err` when EOF is encountered during escape processing.
    fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read()?;
        if ch == 'r' as i32 {
            return Ok(CR as i32);
        }
        if ch == 'n' as i32 {
            return Ok(LF as i32);
        }
        if ch == 't' as i32 {
            return Ok(TAB as i32);
        }
        if ch == 'b' as i32 {
            return Ok(BACKSPACE as i32);
        }
        if ch == 'f' as i32 {
            return Ok(FF as i32);
        }
        if ch == CR as i32
            || ch == LF as i32
            || ch == FF as i32
            || ch == TAB as i32
            || ch == BACKSPACE as i32
        {
            return Ok(ch);
        }
        if ch == EOF {
            return Err(CsvError::EofWhileProcessingEscape(
                "EOF while processing escape sequence".to_string(),
            ));
        }
        if self.is_meta_char(ch) {
            return Ok(ch);
        }
        // Not a recognised escape — signal "emit literally" via EOF sentinel.
        Ok(EOF)
    }

    /// Appends the character(s) for one escaped position to `token.content`.
    fn append_next_escaped_character_to_token(
        &mut self,
        token: &mut Token,
    ) -> Result<(), CsvError> {
        if self.is_escape_delimiter()? {
            // The escape-encoded delimiter was consumed; append the raw delimiter.
            let delim: Vec<char> = self.delimiter.clone();
            for ch in delim {
                token.content.push(ch);
            }
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                // Not a recognised sequence → emit escape + the raw character.
                let esc_char = char::from_u32(self.escape as u32)
                    .expect("escape is a valid char");
                token.content.push(esc_char);
                let last = self.reader.last_char();
                if last != EOF && last >= 0 {
                    if let Some(c) = char::from_u32(last as u32) {
                        token.content.push(c);
                    }
                }
            } else {
                if let Some(c) = char::from_u32(unescaped as u32) {
                    token.content.push(c);
                }
            }
        }
        Ok(())
    }

    // ── Token parsers ─────────────────────────────────────────────────────────

    /// Parses an unquoted field into `token`, starting with character `ch`.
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
            } else if cur >= 0 {
                // SAFETY: cur comes from a validated UTF-8 stream (non-EOF, non-error)
                token.content.push(unsafe { char::from_u32_unchecked(cur as u32) });
                // Bulk-read additional plain ASCII chars to avoid per-char overhead
                self.reader.read_ascii_bulk(&mut token.content, &self.bulk_stop_bytes)?;
            }
            cur = self.reader.read()?;
        }
        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }
        Ok(())
    }

    /// Parses a quoted (encapsulated) field into `token`.
    ///
    /// Called immediately after the opening quote character has been consumed.
    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        token.is_quoted = true;
        let start_line_number = self.current_line_number();
        loop {
            let c = self.reader.read()?;
            if self.is_quote_char(c) {
                let next_peek = self.reader.peek()?;
                if self.is_quote_char(next_peek) {
                    // Doubled-quote escape → literal quote in output.
                    let c2 = self.reader.read()?;
                    if c2 >= 0 {
                        token.content.push(unsafe { char::from_u32_unchecked(c2 as u32) });
                    }
                } else {
                    // Closing quote found — consume until delimiter / EOL / EOF.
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
                            if let Some(ch) = char::from_u32(c2 as u32) {
                                token.content.push(ch);
                            }
                        } else {
                            // Whitespace is silently consumed; anything else is an error.
                            let is_ws = c2 >= 0
                                && char::from_u32(c2 as u32)
                                    .map(|ch| ch.is_whitespace())
                                    .unwrap_or(false);
                            if !is_ws {
                                return Err(CsvError::InvalidCharAfterEncapsulatedToken(
                                    format!(
                                        "Invalid character between encapsulated token and \
                                         delimiter at line: {}, position: {}",
                                        self.current_line_number(),
                                        self.character_position()
                                    ),
                                ));
                            }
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
                return Err(CsvError::UnterminatedEncapsulatedToken(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line_number
                )));
            } else if c >= 0 {
                token.content.push(unsafe { char::from_u32_unchecked(c as u32) });
            }
        }
    }

    // ── Main entry point ──────────────────────────────────────────────────────

    /// Reads the next token from the input into `token`, returning it.
    pub fn next_token<'a>(&mut self, token: &'a mut Token) -> Result<&'a Token, CsvError> {
        let mut last_char = self.reader.last_char();
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // Skip blank lines when configured.
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = TokenType::Eof;
                    return Ok(token);
                }
            }
        }

        // EOF guard (incl. trailing-delimiter guard).
        if self.is_end_of_file(last_char)
            || (!self.is_last_token_delimiter && self.is_end_of_file(c))
        {
            token.token_type = TokenType::Eof;
            return Ok(token);
        }

        // Comment line detection.
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            let line = self.reader.read_line()?;
            match line {
                None => {
                    token.token_type = TokenType::Eof;
                    return Ok(token);
                }
                Some(l) => {
                    token.content.push_str(l.trim());
                    token.token_type = TokenType::Comment;
                    return Ok(token);
                }
            }
        }

        // Main dispatch loop.
        while token.token_type == TokenType::Invalid {
            let mut delimiter_flag = false;

            // Skip leading whitespace when ignoreSurroundingSpaces is on.
            if self.ignore_surrounding_spaces {
                while char_is_whitespace(c) && !eol {
                    if self.is_delimiter(c)? {
                        delimiter_flag = true;
                        break;
                    }
                    c = self.reader.read()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if delimiter_flag || self.is_delimiter(c)? {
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

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Trims trailing whitespace from `s` in-place (mirrors `trimTrailingSpaces`).
fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end_matches(|c: char| c.is_whitespace()).len();
    s.truncate(trimmed_len);
}

/// Returns `true` when `ch` (as i32) is a whitespace character.
/// Mirrors Java's `Character.isWhitespace((char) ch)` — negative values return false.
#[inline]
fn char_is_whitespace(ch: i32) -> bool {
    if ch < 0 {
        return false;
    }
    char::from_u32(ch as u32)
        .map(|c| c.is_whitespace())
        .unwrap_or(false)
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    use crate::format::CsvFormatBuilder;
    use crate::reader::ExtendedBufferedReader;

    fn lexer_from(input: &str) -> Lexer<Cursor<Vec<u8>>> {
        let fmt = CsvFormatBuilder::default().get();
        let reader = ExtendedBufferedReader::new(Cursor::new(input.as_bytes().to_vec()));
        Lexer::new(fmt, reader)
    }

    fn lexer_with(input: &str, fmt: crate::format::CsvFormat) -> Lexer<Cursor<Vec<u8>>> {
        let reader = ExtendedBufferedReader::new(Cursor::new(input.as_bytes().to_vec()));
        Lexer::new(fmt, reader)
    }

    fn collect_tokens(lex: &mut Lexer<Cursor<Vec<u8>>>) -> Vec<(TokenType, String)> {
        let mut out = Vec::new();
        loop {
            let mut tok = Token::new();
            lex.next_token(&mut tok).unwrap();
            let ty = tok.token_type;
            let content = tok.content.clone();
            out.push((ty, content));
            if ty == TokenType::Eof {
                break;
            }
        }
        out
    }

    #[test]
    fn test_empty_input() {
        let mut lex = lexer_from("");
        let tokens = collect_tokens(&mut lex);
        assert_eq!(tokens, vec![(TokenType::Eof, String::new())]);
    }

    #[test]
    fn test_single_field() {
        let mut lex = lexer_from("hello");
        let tokens = collect_tokens(&mut lex);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Eof, "hello".to_string()),
            ]
        );
    }

    #[test]
    fn test_two_fields_comma() {
        let mut lex = lexer_from("a,b");
        let tokens = collect_tokens(&mut lex);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Token, "a".to_string()),
                (TokenType::Eof, "b".to_string()),
            ]
        );
    }

    #[test]
    fn test_two_records_lf() {
        let mut lex = lexer_from("a,b\nc,d");
        let tokens = collect_tokens(&mut lex);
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
    fn test_crlf_eol() {
        let mut lex = lexer_from("x\r\ny");
        let tokens = collect_tokens(&mut lex);
        assert_eq!(
            tokens,
            vec![
                (TokenType::EoRecord, "x".to_string()),
                (TokenType::Eof, "y".to_string()),
            ]
        );
    }

    #[test]
    fn test_quoted_field() {
        let mut lex = lexer_from("\"hello\"");
        let tokens = collect_tokens(&mut lex);
        assert_eq!(
            tokens,
            vec![(TokenType::Eof, "hello".to_string())]
        );
        // Would be isQuoted=true; test type only here
    }

    #[test]
    fn test_doubled_quote() {
        let mut lex = lexer_from("\"a\"\"b\"");
        let tokens = collect_tokens(&mut lex);
        assert_eq!(
            tokens,
            vec![(TokenType::Eof, "a\"b".to_string())]
        );
    }

    #[test]
    fn test_empty_lines_skipped() {
        // Default format ignores empty lines
        let mut lex = lexer_from("\n\na,b");
        let tokens = collect_tokens(&mut lex);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Token, "a".to_string()),
                (TokenType::Eof, "b".to_string()),
            ]
        );
    }

    #[test]
    fn test_comment_line() {
        let fmt = CsvFormatBuilder::default()
            .set_comment_marker(Some('#'))
            .get();
        let mut lex = lexer_with("# comment\na,b", fmt);
        let tokens = collect_tokens(&mut lex);
        assert_eq!(tokens[0], (TokenType::Comment, "comment".to_string()));
        assert_eq!(tokens[1], (TokenType::Token, "a".to_string()));
    }

    #[test]
    fn test_trailing_delimiter_empty_last_token() {
        // "a," — trailing delimiter → empty final token
        let mut lex = lexer_from("a,");
        let tokens = collect_tokens(&mut lex);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Token, "a".to_string()),
                (TokenType::Eof, String::new()),
            ]
        );
    }

    #[test]
    fn test_ignore_surrounding_spaces() {
        let fmt = CsvFormatBuilder::default()
            .set_ignore_surrounding_spaces(true)
            .get();
        let mut lex = lexer_with("  a  ,  b  ", fmt);
        let tokens = collect_tokens(&mut lex);
        assert_eq!(
            tokens,
            vec![
                (TokenType::Token, "a".to_string()),
                (TokenType::Eof, "b".to_string()),
            ]
        );
    }

    #[test]
    fn test_escape_in_simple_token() {
        let fmt = CsvFormatBuilder::default()
            .set_escape(Some('\\'))
            .get();
        let mut lex = lexer_with("a\\,b,c", fmt);
        let tokens = collect_tokens(&mut lex);
        // \\, is an escape-encoded delimiter → should produce "a,b" as one token
        // Actually: isEscapeDelimiter checks next char after escape is delimiter[0]
        // input: a \\ , b , c
        // after 'a', reads '\\' -> escape
        // appendNextEscapedCharacterToToken -> isEscapeDelimiter peeks ',' matches delimiter[0]
        // -> consumes ',' -> appends delimiter to content
        // continues: reads 'b', then ',' (delimiter) -> TOKEN
        assert_eq!(tokens[0], (TokenType::Token, "a,b".to_string()));
        assert_eq!(tokens[1], (TokenType::Eof, "c".to_string()));
    }

    #[test]
    fn test_lenient_eof_in_quoted() {
        let fmt = CsvFormatBuilder::default()
            .set_lenient_eof(true)
            .get();
        let mut lex = lexer_with("\"unterminated", fmt);
        let tokens = collect_tokens(&mut lex);
        assert_eq!(tokens[0].0, TokenType::Eof);
        assert_eq!(tokens[0].1, "unterminated");
    }

    #[test]
    fn test_strict_eof_in_quoted() {
        let fmt = CsvFormatBuilder::default()
            .set_lenient_eof(false)
            .get();
        let mut lex = lexer_with("\"unterminated", fmt);
        let mut tok = Token::new();
        let result = lex.next_token(&mut tok);
        assert!(result.is_err());
    }

    #[test]
    fn test_first_eol_lf() {
        let mut lex = lexer_from("a\nb");
        collect_tokens(&mut lex);
        assert_eq!(lex.first_eol(), Some("\n"));
    }

    #[test]
    fn test_first_eol_crlf() {
        let mut lex = lexer_from("a\r\nb");
        collect_tokens(&mut lex);
        assert_eq!(lex.first_eol(), Some("\r\n"));
    }
}
