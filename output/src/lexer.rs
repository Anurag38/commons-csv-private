use crate::constants;
use crate::error::{CsvError, Result};
use crate::format::CsvFormat;
use crate::reader::{ExtendedBufferedReader, EOF};
use crate::token::{Token, TokenType};
use std::io::Read;

const CR: i32 = constants::CR as i32;
const LF: i32 = constants::LF as i32;

/// Tokenizer for CSV input, analogous to Java's Lexer.
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    delimiter: Vec<char>,
    escape: i32,
    quote_char: i32,
    comment_start: i32,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
    first_eol: Option<String>,
    is_last_token_delimiter: bool,
}

impl<R: Read> Lexer<R> {
    /// Create a new Lexer for the given reader and format.
    pub fn new(reader: ExtendedBufferedReader<R>, format: &CsvFormat) -> Self {
        let delimiter: Vec<char> = format.delimiter().chars().collect();
        let escape = format.escape_character().map(|c| c as i32).unwrap_or(constants::UNDEFINED);
        let quote_char = format.quote_character().map(|c| c as i32).unwrap_or(constants::UNDEFINED);
        let comment_start = format.comment_marker().map(|c| c as i32).unwrap_or(constants::UNDEFINED);
        Lexer {
            reader,
            delimiter,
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

    fn is_delimiter(&mut self, ch: i32) -> Result<bool> {
        self.is_last_token_delimiter = false;
        if self.delimiter.is_empty() || ch != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Multi-char delimiter: peek remaining chars
        let remaining = self.delimiter.len() - 1;
        let mut peek_buf = vec!['\0'; remaining];
        self.reader.peek_chars(&mut peek_buf)?;
        for (i, &pc) in peek_buf.iter().enumerate() {
            if pc != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        // Consume the remaining delimiter chars
        let mut consume_buf = vec!['\0'; remaining];
        let count = self.reader.read_chars(&mut consume_buf)?;
        self.is_last_token_delimiter = count == remaining;
        Ok(self.is_last_token_delimiter)
    }

    fn is_escape_delimiter(&mut self) -> Result<bool> {
        // For delimiter "[|]" and escape '!', returns true for "![!|!]"
        // The escape char has already been read. We look for:
        //   delimiter[0], escape, delimiter[1], escape, delimiter[2], ...
        // Total chars to peek: 2*delimiter.len() - 1
        let n = 2 * self.delimiter.len() - 1;
        let mut buf = vec!['\0'; n];
        self.reader.peek_chars(&mut buf)?;
        if buf[0] != self.delimiter[0] {
            return Ok(false);
        }
        for i in 1..self.delimiter.len() {
            if buf[2 * i - 1] as i32 != self.escape || buf[2 * i] != self.delimiter[i] {
                return Ok(false);
            }
        }
        // Consume
        let mut consume_buf = vec!['\0'; n];
        let count = self.reader.read_chars(&mut consume_buf)?;
        Ok(count == n)
    }

    fn is_end_of_file(&self, ch: i32) -> bool {
        ch == EOF
    }

    fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF || ch == CR || ch == constants::UNDEFINED
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    /// Consume LF after CR (i.e., handle CRLF as one line break), set first_eol.
    /// Returns true if ch is a line terminator.
    fn read_end_of_line(&mut self, ch: i32) -> Result<bool> {
        let mut cur = ch;
        if cur == CR && self.reader.peek()? == LF {
            cur = self.reader.read()?;
            if self.first_eol.is_none() {
                self.first_eol = Some(constants::CRLF.to_string());
            }
        }
        if self.first_eol.is_none() {
            if cur == LF {
                self.first_eol = Some(constants::LF.to_string());
            } else if cur == CR {
                self.first_eol = Some(constants::CR.to_string());
            }
        }
        Ok(cur == LF || cur == CR)
    }

    fn read_escape(&mut self) -> Result<i32> {
        let ch = self.reader.read()?;
        match ch {
            c if c == 'r' as i32 => Ok(CR),
            c if c == 'n' as i32 => Ok(LF),
            c if c == 't' as i32 => Ok(constants::TAB as i32),
            c if c == 'b' as i32 => Ok(constants::BACKSPACE as i32),
            c if c == 'f' as i32 => Ok(constants::FF as i32),
            c if c == CR || c == LF || c == constants::FF as i32
                || c == constants::TAB as i32 || c == constants::BACKSPACE as i32 =>
            {
                Ok(c)
            }
            EOF => Err(CsvError::new("EOF while processing escape sequence")),
            c => {
                if self.is_meta_char(c) {
                    Ok(c)
                } else {
                    // Return EOF sentinel to indicate unknown escape — caller appends raw
                    Ok(EOF)
                }
            }
        }
    }

    fn append_next_escaped_char(&mut self, token: &mut Token) -> Result<()> {
        if self.is_escape_delimiter()? {
            let delim: String = self.delimiter.iter().collect();
            token.content.push_str(&delim);
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                // unexpected char after escape: append escape + last char
                let esc_ch = char::from_u32(self.escape as u32).unwrap_or('\\');
                let last = self.reader.last_char();
                token.content.push(esc_ch);
                if last != EOF {
                    if let Some(c) = char::from_u32(last as u32) {
                        token.content.push(c);
                    }
                }
            } else {
                token.content.push(char::from_u32(unescaped as u32).unwrap_or('\0'));
            }
        }
        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<()> {
        token.is_quoted = true;
        let start_line = self.reader.line_number();
        loop {
            let c = self.reader.read()?;
            if self.is_quote_char(c) {
                let next_peek = self.reader.peek()?;
                if self.is_quote_char(next_peek) {
                    // Doubled quote -> literal quote
                    let c2 = self.reader.read()?;
                    token.content.push(char::from_u32(c2 as u32).unwrap_or('\0'));
                } else {
                    // End of encapsulated token — consume optional whitespace until delimiter/EOL/EOF
                    loop {
                        let c2 = self.reader.read()?;
                        if self.is_delimiter(c2)? {
                            token.type_ = TokenType::Token;
                            return Ok(());
                        }
                        if self.is_end_of_file(c2) {
                            token.type_ = TokenType::Eof;
                            token.is_ready = true;
                            return Ok(());
                        }
                        if self.read_end_of_line(c2)? {
                            token.type_ = TokenType::EoRecord;
                            return Ok(());
                        }
                        if self.trailing_data {
                            token.content.push(char::from_u32(c2 as u32).unwrap_or('\0'));
                        } else if !char::from_u32(c2 as u32).map(|c| c.is_whitespace()).unwrap_or(false) {
                            return Err(CsvError::new(format!(
                                "Invalid character between encapsulated token and delimiter at line: {}, position: {}",
                                self.reader.line_number(),
                                self.reader.position()
                            )));
                        }
                    }
                }
            } else if self.is_escape(c) {
                self.append_next_escaped_char(token)?;
            } else if self.is_end_of_file(c) {
                if self.lenient_eof {
                    token.type_ = TokenType::Eof;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(CsvError::new(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line
                )));
            } else {
                token.content.push(char::from_u32(c as u32).unwrap_or('\0'));
            }
        }
    }

    fn parse_simple_token(&mut self, token: &mut Token, ch: i32) -> Result<()> {
        let mut cur = ch;
        loop {
            if self.read_end_of_line(cur)? {
                token.type_ = TokenType::EoRecord;
                break;
            }
            if self.is_end_of_file(cur) {
                token.type_ = TokenType::Eof;
                token.is_ready = true;
                break;
            }
            if self.is_delimiter(cur)? {
                token.type_ = TokenType::Token;
                break;
            }
            if self.is_escape(cur) {
                self.append_next_escaped_char(token)?;
            } else {
                token.content.push(char::from_u32(cur as u32).unwrap_or('\0'));
            }
            cur = self.reader.read()?;
        }
        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }
        Ok(())
    }

    /// Read the next token from the input, reusing the provided Token object.
    /// The caller must reset the token before calling.
    pub fn next_token(&mut self, token: &mut Token) -> Result<()> {
        let mut last_char = self.reader.last_char();
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        // Empty line skipping
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.type_ = TokenType::Eof;
                    return Ok(());
                }
            }
        }

        // EOF checks
        if self.is_end_of_file(last_char) || (!self.is_last_token_delimiter && self.is_end_of_file(c)) {
            token.type_ = TokenType::Eof;
            return Ok(());
        }

        // Comment
        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            match self.reader.read_line()? {
                None => {
                    token.type_ = TokenType::Eof;
                    return Ok(());
                }
                Some(line) => {
                    let comment = line.trim().to_string();
                    token.content.push_str(&comment);
                    token.type_ = TokenType::Comment;
                    return Ok(());
                }
            }
        }

        // Main token loop
        while token.type_ == TokenType::Invalid {
            let mut delimiter = false;

            // Skip surrounding whitespace at start
            if self.ignore_surrounding_spaces {
                let mut cur = c;
                while char::from_u32(cur as u32).map(|c| c.is_whitespace()).unwrap_or(false) && !eol {
                    if self.is_delimiter(cur)? {
                        delimiter = true;
                        break;
                    }
                    cur = self.reader.read()?;
                    eol = self.read_end_of_line(cur)?;
                }
                c = cur;
            }

            if delimiter || self.is_delimiter(c)? {
                token.type_ = TokenType::Token;
            } else if eol {
                token.type_ = TokenType::EoRecord;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token)?;
            } else if self.is_end_of_file(c) {
                token.type_ = TokenType::Eof;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
            }
        }
        Ok(())
    }

    /// Returns the first EOL sequence seen (if any).
    pub fn first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Returns the current line number.
    pub fn line_number(&self) -> u64 {
        self.reader.line_number()
    }

    /// Returns the current character position.
    pub fn character_position(&self) -> u64 {
        self.reader.position()
    }
}

fn trim_trailing_spaces(s: &mut String) {
    let trimmed_len = s.trim_end_matches(|c: char| c.is_whitespace()).len();
    s.truncate(trimmed_len);
}
