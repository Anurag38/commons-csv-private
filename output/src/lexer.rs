use crate::{CsvFormat, ExtendedBufferedReader, Token, TokenType, CsvError, CR, LF, CRLF};

pub struct Lexer {
    pub(crate) format: CsvFormat,
    pub(crate) reader: ExtendedBufferedReader,
    pub(crate) first_eol: Option<String>,
    delimiter: Vec<char>,
    escape: Option<char>,
    quote_char: Option<char>,
    comment_start: Option<char>,
    ignore_surrounding_spaces: bool,
    ignore_empty_lines: bool,
    lenient_eof: bool,
    trailing_data: bool,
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
        // Get the last read char (required for empty line detection)
        let mut last_char = self.reader.get_last_char();
        let mut last_was_eof = self.reader.last_was_eof();
        // Read next char
        let mut c = self.reader.read();
        let mut c_eof = self.reader.last_was_eof();
        // Check EOL
        let mut eol = self.read_end_of_line(c)?;

        // Empty line detection: eol AND (last char was EOL or beginning)
        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char, last_was_eof) {
                last_char = c;
                last_was_eof = c_eof;
                c = self.reader.read();
                c_eof = self.reader.last_was_eof();
                eol = self.read_end_of_line(c)?;
                // reached EOF without any content
                if c.is_none() && c_eof {
                    token.ttype = TokenType::Eof;
                    return Ok(());
                }
            }
        }

        // Did we reach EOF during the last iteration already?
        if self.is_end_of_file(last_char, last_was_eof)
            || (!self.is_last_token_delimiter && self.is_end_of_file(c, c_eof))
        {
            token.ttype = TokenType::Eof;
            return Ok(());
        }

        if self.is_start_of_line(last_char, last_was_eof) && self.is_comment_start(c) {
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

        // Main token loop
        while token.ttype == TokenType::Invalid {
            let mut delimiter_matched = false;

            // Ignore whitespace at beginning of token
            if self.ignore_surrounding_spaces {
                while c.map(|ch| ch.is_whitespace()).unwrap_or(false) && !eol {
                    if self.is_delimiter(c)? {
                        delimiter_matched = true;
                        break;
                    }
                    c = self.reader.read();
                    c_eof = self.reader.last_was_eof();
                    eol = self.read_end_of_line(c)?;
                }
            }

            if delimiter_matched || self.is_delimiter(c)? {
                token.ttype = TokenType::Token;
            } else if eol {
                token.ttype = TokenType::EoRecord;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token)?;
            } else if self.is_end_of_file(c, c_eof) {
                token.ttype = TokenType::Eof;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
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

    fn is_delimiter(&mut self, c: Option<char>) -> Result<bool, CsvError> {
        self.is_last_token_delimiter = false;
        if c != self.delimiter.first().copied() {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        // Multi-char delimiter: peek the remaining chars
        let n = self.delimiter.len() - 1;
        let mut buf = vec!['\0'; n];
        self.reader.peek_buf(&mut buf);
        for i in 0..n {
            if buf[i] != self.delimiter[i + 1] {
                return Ok(false);
            }
        }
        // Consume the rest
        let ok = self.reader.read_n(n);
        self.is_last_token_delimiter = ok;
        Ok(ok)
    }

    fn is_escape_delimiter(&mut self) -> bool {
        let n = 2 * self.delimiter.len() - 1;
        let mut buf = vec!['\0'; n];
        self.reader.peek_buf(&mut buf);
        if buf.is_empty() || buf[0] != self.delimiter[0] {
            return false;
        }
        for i in 1..self.delimiter.len() {
            let esc_ch = self.escape.unwrap_or('\0');
            if buf[2 * i] != self.delimiter[i] || buf[2 * i - 1] != esc_ch {
                return false;
            }
        }
        self.reader.read_n(n)
    }

    fn is_quote_char(&self, c: Option<char>) -> bool {
        c.is_some() && c == self.quote_char
    }

    fn is_escape(&self, c: Option<char>) -> bool {
        c.is_some() && c == self.escape
    }

    fn is_comment_start(&self, c: Option<char>) -> bool {
        c.is_some() && c == self.comment_start
    }

    fn is_meta_char(&self, c: Option<char>) -> bool {
        c.is_some() && (c == self.escape || c == self.quote_char || c == self.comment_start)
    }

    /// Returns true if c is a start-of-line character (CR, LF, or UNDEFINED).
    /// Note: EOF is NOT a start-of-line (Java: UNDEFINED yes, EOF no).
    fn is_start_of_line(&self, c: Option<char>, is_eof: bool) -> bool {
        c == Some(CR) || c == Some(LF) || (c.is_none() && !is_eof)
    }

    fn is_end_of_file(&self, c: Option<char>, is_eof: bool) -> bool {
        c.is_none() && is_eof
    }

    /// Reads end of line. Consumes LF after CR (CRLF → counts as one EOL).
    /// Sets first_eol. Returns true if EOL was encountered.
    fn read_end_of_line(&mut self, c: Option<char>) -> Result<bool, CsvError> {
        if c == Some(CR) && self.reader.peek() == Some(LF) {
            self.reader.read();
            if self.first_eol.is_none() {
                self.first_eol = Some(CRLF.to_string());
            }
            return Ok(true);
        }
        if self.first_eol.is_none() {
            if c == Some(LF) {
                self.first_eol = Some(LF.to_string());
            } else if c == Some(CR) {
                self.first_eol = Some(CR.to_string());
            }
        }
        Ok(c == Some(LF) || c == Some(CR))
    }

    /// Read the escape sequence after the escape char has been consumed.
    /// Returns Ok(Some(c)) for a mapped char, Ok(None) to signal "append raw", Err for error.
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
                if self.is_meta_char(Some(c)) {
                    Ok(Some(c))
                } else {
                    // Unexpected char - return None to signal "append escape + last char"
                    Ok(None)
                }
            }
        }
    }

    fn append_next_escaped_char(&mut self, token: &mut Token) -> Result<(), CsvError> {
        if self.is_escape_delimiter() {
            let delim = self.delimiter.clone();
            for c in &delim {
                token.content.push(*c);
            }
        } else {
            let result = self.read_escape()?;
            match result {
                None => {
                    // append escape + last char
                    if let Some(esc) = self.escape {
                        token.content.push(esc);
                    }
                    if let Some(last) = self.reader.get_last_char() {
                        token.content.push(last);
                    }
                }
                Some(c) => {
                    token.content.push(c);
                }
            }
        }
        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<(), CsvError> {
        token.is_quoted = true;
        let start_line = self.get_current_line_number();
        loop {
            let c = self.reader.read();
            let c_eof = self.reader.last_was_eof();
            if self.is_quote_char(c) {
                if self.is_quote_char(self.reader.peek()) {
                    // doubled quote → append one quote
                    let ch = self.reader.read();
                    if let Some(qc) = ch {
                        token.content.push(qc);
                    }
                } else {
                    // closing quote reached; skip optional whitespace until delimiter/EOL/EOF
                    loop {
                        let c2 = self.reader.read();
                        let c2_eof = self.reader.last_was_eof();
                        if self.is_delimiter(c2)? {
                            token.ttype = TokenType::Token;
                            return Ok(());
                        }
                        if self.is_end_of_file(c2, c2_eof) {
                            token.ttype = TokenType::Eof;
                            token.is_ready = true;
                            return Ok(());
                        }
                        if self.read_end_of_line(c2)? {
                            token.ttype = TokenType::EoRecord;
                            return Ok(());
                        }
                        if self.trailing_data {
                            if let Some(ch) = c2 {
                                token.content.push(ch);
                            }
                        } else if !c2.map(|ch| ch.is_whitespace()).unwrap_or(false) {
                            return Err(CsvError::Csv(format!(
                                "Invalid character between encapsulated token and delimiter at line: {}, position: {}",
                                self.get_current_line_number(),
                                self.reader.get_position()
                            )));
                        }
                    }
                }
            } else if self.is_escape(c) {
                self.append_next_escaped_char(token)?;
            } else if self.is_end_of_file(c, c_eof) {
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
                if let Some(ch) = c {
                    token.content.push(ch);
                }
            }
        }
    }

    fn parse_simple_token(&mut self, token: &mut Token, ch: Option<char>) -> Result<(), CsvError> {
        // ch is guaranteed non-EOF when called from next_token
        let mut cur = ch;
        let mut cur_is_eof = false; // ch is always Some(char) on first entry
        loop {
            // Check EOL first (readEndOfLine may consume a second char for CRLF)
            if self.read_end_of_line(cur)? {
                token.ttype = TokenType::EoRecord;
                break;
            }
            if self.is_end_of_file(cur, cur_is_eof) {
                token.ttype = TokenType::Eof;
                token.is_ready = true;
                break;
            }
            if self.is_delimiter(cur)? {
                token.ttype = TokenType::Token;
                break;
            }
            if self.is_escape(cur) {
                self.append_next_escaped_char(token)?;
            } else {
                if let Some(c) = cur {
                    token.content.push(c);
                }
            }
            cur = self.reader.read();
            cur_is_eof = self.reader.last_was_eof();
        }

        if self.ignore_surrounding_spaces {
            let trimmed = token.content.trim_end().to_string();
            token.content = trimmed;
        }

        Ok(())
    }
}
