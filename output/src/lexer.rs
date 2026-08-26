use crate::{CsvFormat, ExtendedBufferedReader, Token, TokenType, CsvError, CR, LF};
use crate::reader::CharState;

pub struct Lexer {
    pub(crate) format: CsvFormat,
    pub(crate) reader: ExtendedBufferedReader,
    pub(crate) first_eol: Option<String>,
    /// delimiter as Vec<char> for multi-char support
    delimiter: Vec<char>,
    /// escape char, None if not set
    escape: Option<char>,
    /// quote char, None if not set
    quote_char: Option<char>,
    /// comment marker, None if not set
    comment_start: Option<char>,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
    /// Whether the last token was ended by a delimiter (used for EOF detection).
    is_last_token_delimiter: bool,
}

pub fn new(format: &CsvFormat, reader: ExtendedBufferedReader) -> Lexer {
    let delimiter: Vec<char> = format.delimiter_string().chars().collect();
    let escape = format.escape_char();
    let quote_char = format.quote_char();
    let comment_start = format.comment_marker();
    let ignore_surrounding_spaces = format.ignore_surrounding_spaces();
    let ignore_empty_lines = format.ignore_empty_lines();
    let lenient_eof = format.lenient_eof();
    let trailing_data = format.trailing_data();

    Lexer {
        format: format.clone(),
        reader,
        first_eol: None,
        delimiter,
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

impl Lexer {
    pub fn next_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        // Get the last read char state (needed for empty line detection)
        let mut last_state = self.reader.last_state;

        // Read the next char
        let mut c_opt = self.reader.read();
        // Check for EOL
        let mut eol = self.read_end_of_line(c_opt)?;

        // Empty line detection: eol AND (last char was EOL or beginning)
        if self.ignore_empty_lines {
            while eol && last_state.is_start_of_line() {
                // Advance: what we just read (c_opt) becomes the new lastChar
                last_state = match c_opt {
                    None => CharState::Eof,
                    Some(ch) => CharState::Ch(ch),
                };
                c_opt = self.reader.read();
                eol = self.read_end_of_line(c_opt)?;
                // reached EOF without content
                if c_opt.is_none() {
                    token.ttype = TokenType::Eof;
                    return Ok(());
                }
            }
        }

        // Did we reach EOF during last iteration?
        // Java: isEndOfFile(lastChar) || !isLastTokenDelimiter && isEndOfFile(c)
        if last_state.is_eof() || (!self.is_last_token_delimiter && c_opt.is_none()) {
            token.ttype = TokenType::Eof;
            return Ok(());
        }

        // Comment line detection
        if last_state.is_start_of_line() {
            if let Some(cs) = self.comment_start {
                if c_opt == Some(cs) {
                    let line = self.reader.read_line();
                    match line {
                        None => {
                            token.ttype = TokenType::Eof;
                            return Ok(());
                        }
                        Some(l) => {
                            let comment = l.trim().to_string();
                            token.content.push_str(&comment);
                            token.ttype = TokenType::Comment;
                            return Ok(());
                        }
                    }
                }
            }
        }

        // Main token parsing loop
        while token.ttype == TokenType::Invalid {
            let mut is_delimiter = false;

            // Skip surrounding spaces at beginning of token
            if self.ignore_surrounding_spaces {
                while c_opt.map_or(false, |c| c.is_whitespace()) && !eol {
                    if self.is_delimiter(c_opt)? {
                        is_delimiter = true;
                        break;
                    }
                    c_opt = self.reader.read();
                    eol = self.read_end_of_line(c_opt)?;
                }
            }

            if is_delimiter || self.is_delimiter(c_opt)? {
                // empty token → TOKEN("")
                token.ttype = TokenType::Token;
            } else if eol {
                // empty token → EORECORD
                token.ttype = TokenType::EoRecord;
            } else if self.is_quote_char(c_opt) {
                self.parse_encapsulated_token(token)?;
            } else if c_opt.is_none() {
                // EOF
                token.ttype = TokenType::Eof;
                token.is_ready = true;
            } else {
                // simple token
                self.parse_simple_token(token, c_opt.unwrap())?;
            }
        }

        Ok(())
    }

    pub fn get_first_eol(&self) -> Option<String> {
        self.first_eol.clone()
    }

    pub fn get_current_line_number(&self) -> i64 {
        self.reader.get_line_number()
    }

    // ---- private helpers ----

    fn is_delimiter(&mut self, c_opt: Option<char>) -> Result<bool, CsvError> {
        self.is_last_token_delimiter = false;
        let c = match c_opt {
            None => return Ok(false),
            Some(ch) => ch,
        };
        if c != self.delimiter[0] {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Multi-char delimiter: peek at remaining chars
        let remaining = self.delimiter.len() - 1;
        let mut peek_buf = vec!['\0'; remaining];
        self.reader.peek_buf(&mut peek_buf);
        for i in 0..remaining {
            if peek_buf[i] != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        // Consume the remaining delimiter chars
        let count = self.reader.read_buf(&mut peek_buf);
        self.is_last_token_delimiter = count.is_some();
        Ok(self.is_last_token_delimiter)
    }

    fn is_escape_delimiter(&mut self) -> Result<bool, CsvError> {
        let esc = match self.escape {
            None => return Ok(false),
            Some(e) => e,
        };
        let len = 2 * self.delimiter.len() - 1;
        let mut buf = vec!['\0'; len];
        self.reader.peek_buf(&mut buf);
        if buf[0] != self.delimiter[0] {
            return Ok(false);
        }
        for i in 1..self.delimiter.len() {
            if buf[2 * i] != self.delimiter[i] || buf[2 * i - 1] != esc {
                return Ok(false);
            }
        }
        let count = self.reader.read_buf(&mut buf);
        Ok(count.is_some())
    }

    fn is_quote_char(&self, c_opt: Option<char>) -> bool {
        match (c_opt, self.quote_char) {
            (Some(c), Some(q)) => c == q,
            _ => false,
        }
    }

    fn is_escape_char(&self, c_opt: Option<char>) -> bool {
        match (c_opt, self.escape) {
            (Some(c), Some(e)) => c == e,
            _ => false,
        }
    }

    fn is_meta_char(&self, c: char) -> bool {
        self.escape == Some(c) || self.quote_char == Some(c) || self.comment_start == Some(c)
    }

    /// Reads an escaped character. Returns the unescaped char or None if invalid.
    fn read_escape(&mut self) -> Result<Option<char>, CsvError> {
        let ch = self.reader.read();
        match ch {
            Some('r') => Ok(Some(CR)),
            Some('n') => Ok(Some(LF)),
            Some('t') => Ok(Some('\t')),
            Some('b') => Ok(Some('\x08')),
            Some('f') => Ok(Some('\x0C')),
            Some(c) if c == CR || c == LF || c == '\x0C' || c == '\t' || c == '\x08' => Ok(Some(c)),
            None => Err(CsvError::Csv("EOF while processing escape sequence".to_string())),
            Some(c) => {
                if self.is_meta_char(c) {
                    Ok(Some(c))
                } else {
                    // Unexpected char after escape — return None (caller handles it)
                    Ok(None)
                }
            }
        }
    }

    fn append_next_escaped_char(&mut self, token: &mut Token) -> Result<(), CsvError> {
        if self.is_escape_delimiter()? {
            let delim: String = self.delimiter.iter().collect();
            token.content.push_str(&delim);
        } else {
            let unescaped = self.read_escape()?;
            match unescaped {
                None => {
                    // unexpected char after escape
                    let esc = self.escape.unwrap_or('\\');
                    let last = self.reader.last_char.unwrap_or('\0');
                    token.content.push(esc);
                    token.content.push(last);
                }
                Some(c) => token.content.push(c),
            }
        }
        Ok(())
    }

    /// Greedily reads \n, \r, \r\n. Returns true if a line terminator was seen.
    fn read_end_of_line(&mut self, c_opt: Option<char>) -> Result<bool, CsvError> {
        let c = match c_opt {
            None => return Ok(false),
            Some(ch) => ch,
        };
        if c == CR && self.reader.peek() == Some(LF) {
            self.reader.read();
            if self.first_eol.is_none() {
                self.first_eol = Some("\r\n".to_string());
            }
        } else if self.first_eol.is_none() {
            if c == LF {
                self.first_eol = Some("\n".to_string());
            } else if c == CR {
                self.first_eol = Some("\r".to_string());
            }
        }
        Ok(c == LF || c == CR)
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        token.is_quoted = true;
        let start_line = self.get_current_line_number();
        loop {
            let c_opt = self.reader.read();
            if self.is_quote_char(c_opt) {
                if self.is_quote_char(Some(self.reader.peek().unwrap_or('\0'))) {
                    // doubled quote → single quote in content
                    let c = self.reader.read();
                    if let Some(ch) = c {
                        token.content.push(ch);
                    }
                } else {
                    // closing quote — skip whitespace until delimiter/EOL/EOF
                    loop {
                        let nc = self.reader.read();
                        if self.is_delimiter(nc)? {
                            token.ttype = TokenType::Token;
                            return Ok(());
                        }
                        if nc.is_none() {
                            token.ttype = TokenType::Eof;
                            token.is_ready = true;
                            return Ok(());
                        }
                        if self.read_end_of_line(nc)? {
                            token.ttype = TokenType::EoRecord;
                            return Ok(());
                        }
                        if self.trailing_data {
                            token.content.push(nc.unwrap());
                        } else if !nc.unwrap().is_whitespace() {
                            return Err(CsvError::Csv(format!(
                                "Invalid character between encapsulated token and delimiter at line: {}, position: {}",
                                self.get_current_line_number(),
                                self.reader.get_position()
                            )));
                        }
                    }
                }
            } else if self.is_escape_char(c_opt) {
                self.append_next_escaped_char(token)?;
            } else if c_opt.is_none() {
                if self.lenient_eof {
                    token.ttype = TokenType::Eof;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(CsvError::Csv(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line
                )));
            } else {
                token.content.push(c_opt.unwrap());
            }
        }
    }

    fn parse_simple_token(&mut self, token: &mut Token, first_char: char) -> Result<(), CsvError> {
        let mut cur = Some(first_char);
        loop {
            if self.read_end_of_line(cur)? {
                token.ttype = TokenType::EoRecord;
                break;
            }
            if cur.is_none() {
                token.ttype = TokenType::Eof;
                token.is_ready = true;
                break;
            }
            if self.is_delimiter(cur)? {
                token.ttype = TokenType::Token;
                break;
            }
            // not a terminator
            if self.is_escape_char(cur) {
                self.append_next_escaped_char(token)?;
            } else {
                token.content.push(cur.unwrap());
            }
            cur = self.reader.read();
        }

        if self.ignore_surrounding_spaces {
            let trimmed = token.content.trim_end().to_string();
            token.content = trimmed;
        }

        Ok(())
    }
}
