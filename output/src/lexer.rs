use crate::constants::{CR, END_OF_STREAM, LF, UNDEFINED};
use crate::error::{CsvError, CsvResult};
use crate::ext_reader::ExtendedBufferedReader;
use crate::format::CSVFormat;
use crate::token::{Token, TokenType};
use std::io;

// Sentinel value for "disabled" optional char (mirrors Java nullToDisabled)
const DISABLED: i32 = UNDEFINED;

/// Tokenizer / lexer for CSV input (crate-internal).
/// Mirrors Java's Lexer.
pub(crate) struct Lexer<R: io::Read> {
    pub(crate) format: CSVFormat,
    pub(crate) reader: ExtendedBufferedReader<R>,
    pub(crate) first_eol: Option<String>,
    // Pre-computed from format
    delimiter: Vec<char>,
    delimiter_buf: Vec<i32>,     // for multi-char delimiter peek (len-1)
    escape_delim_buf: Vec<i32>,  // for escape-delimiter peek (2*len-1)
    escape: i32,
    quote_char: i32,
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
    is_last_token_delimiter: bool,
}

impl<R: io::Read> Lexer<R> {
    /// Creates a new Lexer for the given format and reader.
    pub(crate) fn new(format: CSVFormat, reader: ExtendedBufferedReader<R>) -> Self {
        let delimiter: Vec<char> = format.get_delimiter().chars().collect();
        let delim_len = delimiter.len();
        let escape = null_to_disabled(format.get_escape_character());
        let quote_char = null_to_disabled(format.get_quote_character());
        let comment_start = null_to_disabled(format.get_comment_marker());
        let ignore_surrounding_spaces = format.get_ignore_surrounding_spaces();
        let ignore_empty_lines = format.get_ignore_empty_lines();
        let lenient_eof = format.get_lenient_eof();
        let trailing_data = format.get_trailing_data();

        Lexer {
            format,
            reader,
            first_eol: None,
            delimiter,
            delimiter_buf: vec![0i32; delim_len.saturating_sub(1)],
            escape_delim_buf: vec![0i32; if delim_len > 0 { 2 * delim_len - 1 } else { 0 }],
            escape,
            quote_char,
            comment_start,
            ignore_surrounding_spaces,
            ignore_empty_lines,
            lenient_eof,
            trailing_data,
            is_last_token_delimiter: false,
        }
    }

    pub(crate) fn close(&mut self) {
        self.reader.close();
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    pub(crate) fn get_bytes_read(&self) -> u64 {
        self.reader.get_bytes_read()
    }

    /// Returns the current line number.
    pub(crate) fn get_current_line_number(&self) -> u64 {
        self.reader.get_current_line_number()
    }

    /// Returns the current character position.
    pub(crate) fn get_character_position(&self) -> u64 {
        self.reader.get_position()
    }

    /// Returns the first detected end-of-line sequence.
    pub(crate) fn get_first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    // -----------------------------------------------------------------------
    // Character classification helpers
    // -----------------------------------------------------------------------

    pub(crate) fn is_start_of_line(&self, c: i32) -> bool {
        c == LF as i32 || c == CR as i32 || c == UNDEFINED
    }

    pub(crate) fn is_delimiter(&mut self, c: i32) -> io::Result<bool> {
        self.is_last_token_delimiter = false;
        if self.delimiter.is_empty() || c != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Multi-char: peek the rest
        let buf = &mut self.delimiter_buf;
        self.reader.peek_chars(buf)?;
        for (i, &pc) in buf.iter().enumerate() {
            if pc != self.delimiter[i + 1] as i32 {
                return Ok(false);
            }
        }
        // Consume them
        let buf_len = buf.len();
        let mut tmp = vec![0i32; buf_len];
        let count = self.reader.read_chars(&mut tmp)?;
        self.is_last_token_delimiter = count != END_OF_STREAM;
        Ok(self.is_last_token_delimiter)
    }

    pub(crate) fn is_end_of_file(&self, c: i32) -> bool {
        c == END_OF_STREAM
    }

    pub(crate) fn is_escape(&self, c: i32) -> bool {
        c == self.escape
    }

    pub(crate) fn is_quote_char(&self, c: i32) -> bool {
        c == self.quote_char
    }

    pub(crate) fn is_comment_start(&self, c: i32) -> bool {
        c == self.comment_start
    }

    fn is_meta_char(&self, c: i32) -> bool {
        c == self.escape || c == self.quote_char || c == self.comment_start
    }

    /// Tests if next chars are an escape-delimiter sequence.
    /// For delimiter "[|]" and escape '!', checks for "![!|!]".
    fn is_escape_delimiter(&mut self) -> io::Result<bool> {
        let buf = &mut self.escape_delim_buf;
        if buf.is_empty() {
            return Ok(false);
        }
        self.reader.peek_chars(buf)?;
        if buf[0] != self.delimiter[0] as i32 {
            return Ok(false);
        }
        for i in 1..self.delimiter.len() {
            if buf[2 * i] != self.delimiter[i] as i32 || buf[2 * i - 1] != self.escape {
                return Ok(false);
            }
        }
        let buf_len = buf.len();
        let mut tmp = vec![0i32; buf_len];
        let count = self.reader.read_chars(&mut tmp)?;
        Ok(count != END_OF_STREAM)
    }

    pub(crate) fn trim_trailing_spaces(buf: &mut String) {
        let trimmed = buf.trim_end_matches(|c: char| c.is_whitespace()).len();
        buf.truncate(trimmed);
    }

    // -----------------------------------------------------------------------
    // EOL reading
    // -----------------------------------------------------------------------

    /// Consumes CR+LF pair if present; records first EOL style.
    /// Returns true if ch is a line terminator.
    fn read_end_of_line(&mut self, ch: i32) -> io::Result<bool> {
        let mut cur = ch;
        if cur == CR as i32 && self.reader.peek()? == LF as i32 {
            cur = self.reader.read()?;
            if self.first_eol.is_none() {
                self.first_eol = Some(crate::constants::CRLF.to_string());
            }
        }
        if self.first_eol.is_none() {
            if cur == LF as i32 {
                self.first_eol = Some(String::from("\n"));
            } else if cur == CR as i32 {
                self.first_eol = Some(String::from("\r"));
            }
        }
        Ok(cur == LF as i32 || cur == CR as i32)
    }

    // -----------------------------------------------------------------------
    // Escape reading
    // -----------------------------------------------------------------------

    /// Handle an escape sequence. The escape char has just been read.
    /// Returns the unescaped char, or END_OF_STREAM if next char is invalid.
    fn read_escape(&mut self) -> CsvResult<i32> {
        let ch = self.reader.read()?;
        match ch as u8 as char {
            'r' => Ok(CR as i32),
            'n' => Ok(LF as i32),
            't' => Ok(crate::constants::TAB as i32),
            'b' => Ok(crate::constants::BACKSPACE as i32),
            'f' => Ok(crate::constants::FF as i32),
            _ if ch == CR as i32
                || ch == LF as i32
                || ch == crate::constants::FF as i32
                || ch == crate::constants::TAB as i32
                || ch == crate::constants::BACKSPACE as i32 =>
            {
                Ok(ch)
            }
            _ if ch == END_OF_STREAM => {
                Err(CsvError::UncheckedIo("org.apache.commons.csv.CSVException: EOF while processing escape sequence".into()))
            }
            _ => {
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    // Unexpected char — signal with EOF; caller uses getLastChar()
                    Ok(END_OF_STREAM)
                }
            }
        }
    }

    /// Appends the next escaped character to the token's content.
    fn append_next_escaped_char_to_token(&mut self, token: &mut Token) -> CsvResult<()> {
        if self.is_escape_delimiter()? {
            for &ch in &self.delimiter {
                token.content.push(ch);
            }
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == END_OF_STREAM {
                // unexpected char after escape — append escape + char
                let esc = char::from_u32(self.escape as u32).unwrap_or('\0');
                let last = self.reader.get_last_char();
                let last_ch = char::from_u32(last as u32).unwrap_or('\0');
                token.content.push(esc);
                token.content.push(last_ch);
            } else {
                token.content.push(char::from_u32(unescaped as u32).unwrap_or('\0'));
            }
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Token parsing
    // -----------------------------------------------------------------------

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> CsvResult<()> {
        token.is_quoted = true;
        let start_line = self.get_current_line_number();
        loop {
            let c = self.reader.read()?;
            if self.is_quote_char(c) {
                let next_peek = self.reader.peek()?;
                if self.is_quote_char(next_peek) {
                    // doubled quote → single quote in content
                    let c2 = self.reader.read()?;
                    token.content.push(char::from_u32(c2 as u32).unwrap_or('\0'));
                } else {
                    // end of encapsulated token: skip whitespace until delimiter/EOL/EOF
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
                            token.token_type = TokenType::Eorec;
                            return Ok(());
                        }
                        if self.trailing_data {
                            token.content.push(char::from_u32(c2 as u32).unwrap_or('\0'));
                        } else if !(c2 as u8 as char).is_whitespace() {
                            return Err(CsvError::UncheckedIo(format!(
                                "org.apache.commons.csv.CSVException: Invalid character between encapsulated token and delimiter at line: {}, position: {}",
                                self.get_current_line_number(),
                                self.get_character_position()
                            )));
                        }
                    }
                }
            } else if self.is_escape(c) {
                self.append_next_escaped_char_to_token(token)?;
            } else if self.is_end_of_file(c) {
                if self.lenient_eof {
                    token.token_type = TokenType::Eof;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(CsvError::UncheckedIo(format!(
                    "org.apache.commons.csv.CSVException: (startline {}) EOF reached before encapsulated token finished",
                    start_line
                )));
            } else {
                token.content.push(char::from_u32(c as u32).unwrap_or('\0'));
            }
        }
    }

    fn parse_simple_token(&mut self, token: &mut Token, ch: i32) -> CsvResult<()> {
        let mut cur = ch;
        loop {
            if self.read_end_of_line(cur)? {
                token.token_type = TokenType::Eorec;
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
                self.append_next_escaped_char_to_token(token)?;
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

    /// Returns the next token from the input.
    /// Caller is responsible for resetting the token before calling.
    pub(crate) fn next_token(&mut self, token: &mut Token) -> CsvResult<()> {
        let mut last_char = self.reader.get_last_char();
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // Empty line detection: skip empty lines when ignoreEmptyLines is set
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

        // Did we reach EOF?
        if self.is_end_of_file(last_char)
            || (!self.is_last_token_delimiter && self.is_end_of_file(c))
        {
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
            let mut is_delim = false;
            // Skip leading whitespace
            if self.ignore_surrounding_spaces {
                let mut cur = c;
                let mut cur_eol = eol;
                while (cur as u8 as char).is_whitespace() && !cur_eol {
                    if self.is_delimiter(cur)? {
                        is_delim = true;
                        break;
                    }
                    cur = self.reader.read()?;
                    cur_eol = self.read_end_of_line(cur)?;
                }
                c = cur;
                eol = cur_eol;
            }

            if is_delim || self.is_delimiter(c)? {
                token.token_type = TokenType::Token;
            } else if eol {
                token.token_type = TokenType::Eorec;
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

fn null_to_disabled(c: Option<char>) -> i32 {
    match c {
        None => DISABLED,
        Some(ch) => ch as i32,
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ext_reader::ExtendedBufferedReader;
    use crate::format::CSVFormat;
    use crate::token::{Token, TokenType};

    fn make_lexer(input: &str, format: CSVFormat) -> Lexer<std::io::Cursor<Vec<u8>>> {
        let reader = ExtendedBufferedReader::new(std::io::Cursor::new(input.as_bytes().to_vec()));
        Lexer::new(format, reader)
    }

    fn collect_tokens(input: &str, format: CSVFormat) -> Vec<(TokenType, String)> {
        let mut lexer = make_lexer(input, format);
        let mut result = Vec::new();
        loop {
            let mut tok = Token::new();
            lexer.next_token(&mut tok).unwrap();
            let tt = tok.token_type;
            result.push((tt, tok.content.clone()));
            if tt == TokenType::Eof {
                break;
            }
        }
        result
    }

    #[test]
    fn test_simple_fields() {
        let tokens = collect_tokens("a,b,c", CSVFormat::default_format());
        // a TOKEN, b TOKEN, c EOF(ready)
        assert_eq!(tokens[0], (TokenType::Token, "a".to_string()));
        assert_eq!(tokens[1], (TokenType::Token, "b".to_string()));
        assert_eq!(tokens[2].0, TokenType::Eof);
        assert_eq!(tokens[2].1, "c");
    }

    #[test]
    fn test_eorec() {
        let tokens = collect_tokens("a,b\nc,d", CSVFormat::default_format());
        assert_eq!(tokens[0], (TokenType::Token, "a".to_string()));
        assert_eq!(tokens[1], (TokenType::Eorec, "b".to_string()));
        assert_eq!(tokens[2], (TokenType::Token, "c".to_string()));
        assert_eq!(tokens[3].0, TokenType::Eof);
    }

    #[test]
    fn test_quoted_field() {
        let tokens = collect_tokens("\"hello\",world", CSVFormat::default_format());
        assert_eq!(tokens[0], (TokenType::Token, "hello".to_string()));
        assert_eq!(tokens[1].1, "world");
        assert!(tokens[0].1 == "hello");
    }

    #[test]
    fn test_quoted_field_doubled_quote() {
        let tokens = collect_tokens("\"he\"\"llo\"", CSVFormat::default_format());
        assert_eq!(tokens[0].1, "he\"llo");
    }

    #[test]
    fn test_empty_fields() {
        let tokens = collect_tokens(",", CSVFormat::default_format());
        assert_eq!(tokens[0], (TokenType::Token, "".to_string()));
        assert_eq!(tokens[1].0, TokenType::Eof);
        assert_eq!(tokens[1].1, "");
    }

    #[test]
    fn test_crlf_eol() {
        let tokens = collect_tokens("a\r\nb", CSVFormat::default_format());
        assert_eq!(tokens[0], (TokenType::Eorec, "a".to_string()));
        assert_eq!(tokens[1].0, TokenType::Eof);
        assert_eq!(tokens[1].1, "b");
    }

    #[test]
    fn test_ignore_empty_lines() {
        let fmt = CSVFormat::default_format(); // ignore_empty_lines=true
        assert!(fmt.get_ignore_empty_lines());
        let tokens = collect_tokens("a\n\nb", fmt);
        // empty line should be skipped
        let non_eof: Vec<_> = tokens.iter().filter(|t| t.0 != TokenType::Eof).collect();
        assert_eq!(non_eof[0].1, "a");
    }

    #[test]
    fn test_comment_line() {
        let fmt = CSVFormat::default_format();
        // DEFAULT uses '#' as comment marker? Let's check
        // actually DEFAULT has no comment marker, use a custom one
        let fmt = fmt.builder().set_comment_marker(Some('#')).get().unwrap();
        let tokens = collect_tokens("# this is a comment\na,b", fmt);
        assert_eq!(tokens[0].0, TokenType::Comment);
        assert!(tokens[0].1.contains("this is a comment"));
    }

    #[test]
    fn test_escape_backslash() {
        let fmt = CSVFormat::default_format()
            .builder()
            .set_escape(Some('\\'))
            .get()
            .unwrap();
        let tokens = collect_tokens("a\\,b,c", fmt);
        // "a,b" should be one token due to escaped delimiter
        assert_eq!(tokens[0].1, "a,b");
        assert_eq!(tokens[0].0, TokenType::Token);
    }

    #[test]
    fn test_ignore_surrounding_spaces() {
        let fmt = CSVFormat::default_format()
            .builder()
            .set_ignore_surrounding_spaces(true)
            .get()
            .unwrap();
        let tokens = collect_tokens("  a  ,  b  ", fmt);
        assert_eq!(tokens[0].1, "a");
        assert_eq!(tokens[1].1, "b");
    }

    #[test]
    fn test_ext_reader_line_number() {
        let mut r = ExtendedBufferedReader::new(std::io::Cursor::new(b"line1\nline2\n".to_vec()));
        // read all chars
        while r.read().unwrap() != END_OF_STREAM {}
        assert_eq!(r.get_current_line_number(), 2);
    }

    #[test]
    fn test_ext_reader_peek() {
        let mut r = ExtendedBufferedReader::new(std::io::Cursor::new(b"ab".to_vec()));
        let peeked = r.peek().unwrap();
        assert_eq!(peeked, 'a' as i32);
        let read = r.read().unwrap();
        assert_eq!(read, 'a' as i32);
        let read2 = r.read().unwrap();
        assert_eq!(read2, 'b' as i32);
    }

    #[test]
    fn test_ext_reader_read_line() {
        let mut r =
            ExtendedBufferedReader::new(std::io::Cursor::new(b"hello\nworld".to_vec()));
        let line1 = r.read_line().unwrap();
        assert_eq!(line1, Some("hello".to_string()));
        let line2 = r.read_line().unwrap();
        assert_eq!(line2, Some("world".to_string()));
        let line3 = r.read_line().unwrap();
        assert_eq!(line3, None);
    }

    #[test]
    fn test_unterminated_quote_error() {
        let fmt = CSVFormat::default_format();
        let mut lexer = make_lexer("\"unterminated", fmt);
        let mut tok = Token::new();
        let result = lexer.next_token(&mut tok);
        assert!(result.is_err());
    }

    #[test]
    fn test_lenient_eof_unterminated_quote() {
        let fmt = CSVFormat::default_format()
            .builder()
            .set_lenient_eof(true)
            .get()
            .unwrap();
        let tokens = collect_tokens("\"unterminated", fmt);
        assert_eq!(tokens[0].0, TokenType::Eof);
        assert_eq!(tokens[0].1, "unterminated");
    }

    #[test]
    fn test_position_tracking() {
        let mut lexer = make_lexer("a,b", CSVFormat::default_format());
        let mut tok = Token::new();
        lexer.next_token(&mut tok).unwrap();
        // After reading "a," the position should be >= 2
        assert!(lexer.get_character_position() >= 2);
    }

    /// Verify that byte-position tracking uses the SOURCE encoding, not UTF-8.
    /// Golden case: input "café,b\n" in ISO-8859-1 where 'é' = 0xE9 (1 byte).
    /// After reading the entire stream, bytes_read should be 8 (c=1,a=1,f=1,é=1,","=1,b=1,"\n"=1 + EOF flush=0 = 7 bytes + newline)
    /// Specifically "café," = 5 bytes, "b" = 1 byte, "\n" = 1 byte => total 7 bytes.
    #[test]
    fn test_byte_position_iso8859_1() {
        // "café,b\n" in ISO-8859-1: c=0x63 a=0x61 f=0x66 é=0xE9 ,=0x2C b=0x62 \n=0x0A
        let input: Vec<u8> = vec![0x63, 0x61, 0x66, 0xE9, 0x2C, 0x62, 0x0A];
        let encoding = encoding_rs::WINDOWS_1252; // closest encoding_rs equivalent to ISO-8859-1
        let mut r = ExtendedBufferedReader::with_charset(
            std::io::Cursor::new(input),
            encoding,
        );
        // Read all characters
        loop {
            let c = r.read().unwrap();
            if c == END_OF_STREAM {
                break;
            }
        }
        // bytes_read should equal 7 (7 bytes in the source, each Latin-1 char = 1 byte)
        assert_eq!(r.get_bytes_read(), 7,
            "ISO-8859-1 'café,b\\n' should be 7 source bytes, not {} (UTF-8 would give 8 for 'é'=2 bytes)",
            r.get_bytes_read());
    }
}
