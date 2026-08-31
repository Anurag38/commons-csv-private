use crate::reader::ExtendedBufferedReader;
use crate::token::{Token, TokenType};
use crate::format::CsvFormat;
use crate::error::CsvError;
use crate::constants::{CR, LF, CRLF};

const EOF: i32 = -1;
/// Sentinel: no char / disabled feature.
const UNDEFINED: i32 = -2;

#[inline(always)]
fn io(e: std::io::Error) -> CsvError {
    CsvError::new(e.to_string())
}

/// Tokenizer state machine for CSV parsing (port of Java Lexer).
pub struct Lexer {
    reader: ExtendedBufferedReader,
    /// Delimiter as code units (supports multi-char delimiters).
    delimiter: Vec<i32>,
    /// Scratch buffer for multi-char delimiter lookahead (len = delimiter.len() - 1).
    delimiter_buf: Vec<i32>,
    /// Scratch buffer for escape-delimiter lookahead (len = 2*delimiter.len() - 1).
    escape_delimiter_buf: Vec<i32>,
    escape: i32,
    quote_char: i32,
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
    first_eol: Option<String>,
    /// Set by is_delimiter(); track whether the last call matched.
    is_last_token_delimiter: bool,
    /// Pre-computed significant-byte table: byte values that must stop bulk scanning.
    significant: [bool; 256],
}

impl Lexer {
    pub fn new(format: CsvFormat, reader: ExtendedBufferedReader) -> Self {
        let delimiter: Vec<i32> = format.delimiter.chars().map(|c| c as i32).collect();
        let dlen = delimiter.len();
        let escape = format.escape_character.map(|c| c as i32).unwrap_or(UNDEFINED);
        let quote_char = format.quote_character.map(|c| c as i32).unwrap_or(UNDEFINED);
        let comment_start = format.comment_marker.map(|c| c as i32).unwrap_or(UNDEFINED);
        let delimiter_buf = vec![0i32; if dlen > 1 { dlen - 1 } else { 0 }];
        let escape_delimiter_buf = vec![0i32; if dlen > 0 { 2 * dlen - 1 } else { 0 }];
        // Build significant-byte table for bulk scanning.
        let mut significant = [false; 256];
        significant[CR as usize] = true;  // CR = 0x0D
        significant[LF as usize] = true;  // LF = 0x0A
        for &d in &delimiter {
            if d >= 0 && (d as usize) < 256 {
                significant[d as usize] = true;
            }
        }
        if escape != UNDEFINED && escape >= 0 && (escape as usize) < 256 {
            significant[escape as usize] = true;
        }
        if quote_char != UNDEFINED && quote_char >= 0 && (quote_char as usize) < 256 {
            significant[quote_char as usize] = true;
        }
        if comment_start != UNDEFINED && comment_start >= 0 && (comment_start as usize) < 256 {
            significant[comment_start as usize] = true;
        }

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
            significant,
        }
    }

    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    /// Check if `ch` starts a delimiter sequence; consumes remaining delimiter chars.
    /// SIDE EFFECT: call at most once per char.
    fn is_delimiter(&mut self, ch: i32) -> Result<bool, CsvError> {
        self.is_last_token_delimiter = false;
        if ch != self.delimiter[0] {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        for slot in &mut self.delimiter_buf {
            *slot = 0;
        }
        self.reader.peek_n(&mut self.delimiter_buf).map_err(io)?;
        for i in 0..self.delimiter_buf.len() {
            if self.delimiter_buf[i] != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        let count = self.reader.read_n(&mut self.delimiter_buf).map_err(io)?;
        self.is_last_token_delimiter = count != EOF;
        Ok(self.is_last_token_delimiter)
    }

    /// Check if the next chars form an escape-delimiter; consume them if so.
    fn is_escape_delimiter(&mut self) -> Result<bool, CsvError> {
        for slot in &mut self.escape_delimiter_buf {
            *slot = 0;
        }
        self.reader.peek_n(&mut self.escape_delimiter_buf).map_err(io)?;
        if self.escape_delimiter_buf.is_empty()
            || self.escape_delimiter_buf[0] != self.delimiter[0]
        {
            return Ok(false);
        }
        for i in 1..self.delimiter.len() {
            if self.escape_delimiter_buf[2 * i] != self.delimiter[i]
                || self.escape_delimiter_buf[2 * i - 1] != self.escape
            {
                return Ok(false);
            }
        }
        let count = self.reader.read_n(&mut self.escape_delimiter_buf).map_err(io)?;
        Ok(count != EOF)
    }

    #[inline(always)]
    fn is_end_of_file(&self, ch: i32) -> bool { ch == EOF }

    #[inline(always)]
    fn is_escape(&self, ch: i32) -> bool { ch == self.escape }

    #[inline(always)]
    fn is_quote_char(&self, ch: i32) -> bool { ch == self.quote_char }

    #[inline(always)]
    fn is_comment_start(&self, ch: i32) -> bool { ch == self.comment_start }

    #[inline(always)]
    fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    /// Java Character.isWhitespace semantics.
    #[inline(always)]
    fn is_whitespace(ch: i32) -> bool {
        if ch < 0 { return false; }
        matches!(ch as u32,
            0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0x1C | 0x1D | 0x1E | 0x1F | 0x20
            | 0x2028 | 0x2029
        )
    }

    /// Greedy CR/LF/CRLF; records first_eol. Returns true if a line ending was consumed.
    fn read_end_of_line(&mut self, ch: i32) -> Result<bool, CsvError> {
        let mut cur = ch;
        if cur == CR as i32 && self.reader.peek().map_err(io)? == LF as i32 {
            cur = self.reader.read().map_err(io)?;
            if self.first_eol.is_none() {
                self.first_eol = Some(CRLF.to_string());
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

    fn read_escape(&mut self) -> Result<i32, CsvError> {
        let ch = self.reader.read().map_err(io)?;
        match ch {
            x if x == b'r' as i32 => Ok(CR as i32),
            x if x == b'n' as i32 => Ok(LF as i32),
            x if x == b't' as i32 => Ok('\t' as i32),
            x if x == b'b' as i32 => Ok('\x08' as i32),
            x if x == b'f' as i32 => Ok('\x0C' as i32),
            x if x == CR as i32
                || x == LF as i32
                || x == '\x0C' as i32
                || x == '\t' as i32
                || x == '\x08' as i32 => Ok(ch),
            EOF => Err(CsvError::new("EOF while processing escape sequence")),
            _ => {
                if self.is_meta_char(ch) {
                    Ok(ch)
                } else {
                    Ok(EOF) // caller keeps both raw chars
                }
            }
        }
    }

    fn append_next_escaped_char_to_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        if self.is_escape_delimiter()? {
            for &d in &self.delimiter.clone() {
                token.content.push(d as u8 as char);
            }
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                token.content.push(self.escape as u8 as char);
                token.content.push(self.reader.last_char() as u8 as char);
            } else {
                token.content.push(unescaped as u8 as char);
            }
        }
        Ok(())
    }

    fn trim_trailing_spaces(buf: &mut String) {
        let trimmed_len = buf
            .trim_end_matches(|c: char| Self::is_whitespace(c as i32))
            .len();
        buf.truncate(trimmed_len);
    }

    fn parse_simple_token(&mut self, token: &mut Token, ch: i32) -> Result<(), CsvError> {
        let mut cur = ch;
        loop {
            if self.read_end_of_line(cur)? {
                token.ttype = TokenType::EoRecord;
                break;
            }
            if self.is_end_of_file(cur) {
                token.ttype = TokenType::Eof;
                token.is_ready = true;
                break;
            }
            if self.is_delimiter(cur)? {
                token.ttype = TokenType::Token;
                break;
            }
            if self.is_escape(cur) {
                self.append_next_escaped_char_to_token(token)?;
            } else {
                token.content.push(cur as u8 as char);
            }
            // Bulk-scan a run of ordinary bytes before the next per-char read.
            self.reader.bulk_read_ordinary_ascii(&self.significant, &mut token.content).map_err(io)?;
            cur = self.reader.read().map_err(io)?;
        }
        if self.ignore_surrounding_spaces {
            Self::trim_trailing_spaces(&mut token.content);
        }
        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        token.is_quoted = true;
        let start_line = self.reader.line_number();
        loop {
            let c = self.reader.read().map_err(io)?;
            if self.is_quote_char(c) {
                let next_peek = self.reader.peek().map_err(io)?;
                if self.is_quote_char(next_peek) {
                    // Doubled quote → literal
                    let c2 = self.reader.read().map_err(io)?;
                    token.content.push(c2 as u8 as char);
                } else {
                    // Closing quote: scan to delimiter/eol/eof
                    loop {
                        let c2 = self.reader.read().map_err(io)?;
                        if self.is_delimiter(c2)? {
                            token.ttype = TokenType::Token;
                            return Ok(());
                        }
                        if self.is_end_of_file(c2) {
                            token.ttype = TokenType::Eof;
                            token.is_ready = true;
                            return Ok(());
                        }
                        if self.read_end_of_line(c2)? {
                            token.ttype = TokenType::EoRecord;
                            return Ok(());
                        }
                        if self.trailing_data {
                            token.content.push(c2 as u8 as char);
                        } else if !Self::is_whitespace(c2) {
                            return Err(CsvError::new(format!(
                                "Invalid character between encapsulated token and delimiter at line: {}, position: {}",
                                self.reader.line_number(), self.reader.position()
                            )));
                        }
                    }
                }
            } else if self.is_escape(c) {
                self.append_next_escaped_char_to_token(token)?;
            } else if self.is_end_of_file(c) {
                if self.lenient_eof {
                    token.ttype = TokenType::Eof;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(CsvError::new(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line
                )));
            } else {
                token.content.push(c as u8 as char);
                // Bulk-scan a run of ordinary bytes inside the quoted field.
                self.reader.bulk_read_ordinary_ascii(&self.significant, &mut token.content).map_err(io)?;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Public API
    // -----------------------------------------------------------------------

    /// Read the next token into `token`.
    pub fn next_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        let mut last_char = self.reader.last_char();
        let mut c = self.reader.read().map_err(io)?;
        let mut eol = self.read_end_of_line(c)?;

        // Skip empty lines
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read().map_err(io)?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.ttype = TokenType::Eof;
                    return Ok(());
                }
            }
        }

        // EOF detection (mirror Java exactly)
        if self.is_end_of_file(last_char)
            || (!self.is_last_token_delimiter && self.is_end_of_file(c))
        {
            token.ttype = TokenType::Eof;
            return Ok(());
        }

        // Comment line
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            match self.reader.read_line().map_err(io)? {
                None => {
                    token.ttype = TokenType::Eof;
                    return Ok(());
                }
                Some(line) => {
                    token.content.push_str(line.trim());
                    token.ttype = TokenType::Comment;
                    return Ok(());
                }
            }
        }

        // Main dispatch loop
        while token.ttype == TokenType::Invalid {
            let mut delimited = false;

            if self.ignore_surrounding_spaces {
                while Self::is_whitespace(c) && !eol {
                    if self.is_delimiter(c)? {
                        delimited = true;
                        break;
                    }
                    c = self.reader.read().map_err(io)?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if delimited || self.is_delimiter(c)? {
                token.ttype = TokenType::Token;
            } else if eol {
                token.ttype = TokenType::EoRecord;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token)?;
            } else if self.is_end_of_file(c) {
                token.ttype = TokenType::Eof;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
            }
        }

        Ok(())
    }

    pub fn first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    pub fn line_number(&self) -> u64 {
        self.reader.line_number()
    }

    pub fn character_position(&self) -> u64 {
        self.reader.position()
    }

    pub fn bytes_read(&self) -> u64 {
        self.reader.bytes_read()
    }

    pub fn is_closed(&self) -> bool {
        false
    }
}
