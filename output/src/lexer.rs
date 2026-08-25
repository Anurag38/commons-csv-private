use std::io::Read;
use crate::constants::{CR, LF, UNDEFINED};
use crate::error::Result;
use crate::format::CsvFormat;
use crate::reader::{ExtendedBufferedReader, EOF};
use crate::token::{Token, TokenType};

/// CSV tokenizer (lexer) state machine.
///
/// Ports `org.apache.commons.csv.Lexer`. Constructed from a [`CsvFormat`] and an
/// [`ExtendedBufferedReader`]; produces a stream of [`Token`] values via
/// [`next_token`](Lexer::next_token).
pub struct Lexer<R: Read> {
    reader: ExtendedBufferedReader<R>,
    format: CsvFormat,
    first_eol: Option<String>,
    is_last_token_delimiter: bool,
}

impl<R: Read> Lexer<R> {
    /// Creates a new Lexer reading from the given reader with the specified format.
    pub fn new(format: CsvFormat, reader: ExtendedBufferedReader<R>) -> Self {
        Lexer {
            reader,
            format,
            first_eol: None,
            is_last_token_delimiter: false,
        }
    }

    /// Returns the first end-of-line sequence encountered, if any.
    pub fn first_eol(&self) -> Option<&str> {
        self.first_eol.as_deref()
    }

    /// Returns whether the last token was followed by a delimiter.
    pub fn is_last_token_delimiter(&self) -> bool {
        self.is_last_token_delimiter
    }

    /// Returns whether the reader is closed.
    pub fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    /// Returns the current line number in the underlying reader.
    pub fn current_line_number(&self) -> u64 {
        self.reader.get_line_number()
    }

    /// Returns the number of characters read so far.
    pub fn character_position(&self) -> u64 {
        self.reader.get_position()
    }

    /// Returns the number of bytes read so far.
    pub fn bytes_read(&self) -> u64 {
        self.reader.get_bytes_read()
    }

    /// Reads the next token from the input, filling `token`.
    pub fn next_token(&mut self, token: &mut Token) -> Result<()> {
        token.reset();

        // Determine if we are at the start of a line before reading the next char
        let last = self.reader.get_last_char();
        let at_line_start = last == CR as i32
            || last == LF as i32
            || last == UNDEFINED
            || last == EOF;

        let mut ch = self.reader.read()?;

        // Skip leading whitespace if ignoreSurroundingSpaces (but not CR/LF/delimiter/EOF)
        if self.format.is_ignore_surrounding_spaces() {
            while ch != EOF
                && ch != CR as i32
                && ch != LF as i32
                && !self.is_delimiter_char(ch)?
                && is_whitespace(ch)
            {
                ch = self.reader.read()?;
            }
        }

        // Check for comment line
        if at_line_start
            && self.format.is_comment_marker_set()
            && ch == self.format.comment_marker().unwrap() as i32
        {
            // Read rest of line as comment content (Java trims the comment)
            let line = self.reader.read_line()?;
            token.content = line.unwrap_or_default().trim().to_string();
            token.token_type = TokenType::Comment;
            token.is_ready = true;
            return Ok(());
        }

        // Main token reading loop
        loop {
            if ch == EOF {
                // EOF: token is ready if we have content or if last was a delimiter
                token.token_type = TokenType::Eof;
                token.is_ready = !token.content.is_empty() || self.is_last_token_delimiter;
                self.is_last_token_delimiter = false;
                break;
            } else if ch == CR as i32 || ch == LF as i32 {
                // End of record
                self.read_end_of_line(ch)?;
                token.token_type = TokenType::EoRecord;
                token.is_ready = true;
                self.is_last_token_delimiter = false;
                break;
            } else if self.is_delimiter_char(ch)? {
                // Delimiter: token ends here
                self.is_last_token_delimiter = true;
                token.token_type = TokenType::Token;
                token.is_ready = true;
                break;
            } else if self.format.is_quote_char_set()
                && ch == self.format.quote_char().unwrap() as i32
            {
                // Quoted token
                self.read_quoted_token(token)?;
                break;
            } else if self.format.is_escape_char_set()
                && ch == self.format.escape_char().unwrap() as i32
            {
                // Escaped char in unquoted context - mirrors Java Lexer.appendNextEscapedCharacterToToken
                let escape_char = self.format.escape_char().unwrap();
                let next = self.reader.read()?;
                if next != EOF {
                    let nc = char::from_u32(next as u32).unwrap_or('\0');
                    // Check if this is an escaped delimiter (e.g., \, or \<TAB>)
                    let delim_chars = self.format.delimiter_chars();
                    let is_escaped_delim = !delim_chars.is_empty() && nc == delim_chars[0];
                    if is_escaped_delim {
                        // Append the delimiter string as a literal
                        for dc in &delim_chars {
                            token.content.push(*dc);
                        }
                        // For multi-char delimiters, the rest would need more handling,
                        // but single-char delimiter is consumed above
                    } else {
                        // Determine unescaped value, matching Java's readEscape()
                        let is_meta = Some(nc) == self.format.escape_char()
                            || Some(nc) == self.format.quote_char()
                            || Some(nc) == self.format.comment_marker();
                        // Also check CR/LF/TAB/BS/FF as literal chars (Java readEscape cases)
                        let is_control = nc == '\r' || nc == '\n' || nc == '\t' || nc == '\x08' || nc == '\x0C';
                        match nc {
                            'n' => token.content.push('\n'),
                            'r' => token.content.push('\r'),
                            't' => token.content.push('\t'),
                            'b' => token.content.push('\x08'),
                            'f' => token.content.push('\x0C'),
                            c if is_control || is_meta => token.content.push(c),
                            c => {
                                // Unknown escape: preserve both escape char and the char (Java behavior)
                                token.content.push(escape_char);
                                token.content.push(c);
                            }
                        }
                    }
                }
                ch = self.reader.read()?;
                continue;
            } else {
                if let Some(c) = char::from_u32(ch as u32) {
                    token.content.push(c);
                }
                ch = self.reader.read()?;
                continue;
            }
        }

        // Trim trailing whitespace if ignoreSurroundingSpaces and not quoted
        if self.format.is_ignore_surrounding_spaces() && !token.is_quoted {
            let trimmed_len = token.content.trim_end_matches(|c: char| {
                c != '\n' && c != '\r' && c.is_whitespace()
            }).len();
            token.content.truncate(trimmed_len);
        }

        Ok(())
    }

    /// Read a quoted token (called after opening quote is already consumed).
    fn read_quoted_token(&mut self, token: &mut Token) -> Result<()> {
        token.is_quoted = true;
        let quote = self.format.quote_char().unwrap();
        let escape = self.format.escape_char();

        loop {
            let ch = self.reader.read()?;
            if ch == EOF {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
                return Ok(());
            }
            let c = match char::from_u32(ch as u32) {
                Some(c) => c,
                None => continue,
            };

            // Check if escape char (and it's different from quote)
            if let Some(esc) = escape {
                if c == esc && esc != quote {
                    let next = self.reader.read()?;
                    if next != EOF {
                        let nc = char::from_u32(next as u32).unwrap_or('\0');
                        let is_meta = Some(nc) == self.format.escape_char()
                            || Some(nc) == self.format.quote_char()
                            || Some(nc) == self.format.comment_marker();
                        let actual = match nc {
                            'n' => '\n',
                            'r' => '\r',
                            't' => '\t',
                            'b' => '\x08',
                            'f' => '\x0C',
                            x if is_meta => x,
                            x => {
                                token.content.push(esc);
                                x
                            }
                        };
                        token.content.push(actual);
                    }
                    continue;
                }
            }

            if c == quote {
                // Could be end-of-quote or doubled quote
                let next = self.reader.peek()?;
                if next == quote as i32 {
                    // Doubled quote → one literal quote
                    self.reader.read()?;
                    token.content.push(quote);
                } else {
                    // End of quoted field
                    break;
                }
            } else {
                token.content.push(c);
            }
        }

        // After closing quote, skip whitespace if ignoreSurroundingSpaces
        if self.format.is_ignore_surrounding_spaces() {
            loop {
                let next = self.reader.peek()?;
                if next == EOF
                    || next == CR as i32
                    || next == LF as i32
                    || self.is_delimiter_peek(next)?
                {
                    break;
                }
                if is_whitespace(next) {
                    self.reader.read()?;
                } else {
                    break;
                }
            }
        }

        // Determine what comes after the closing quote
        let next = self.reader.peek()?;
        if next == EOF {
            token.token_type = TokenType::Eof;
            token.is_ready = true;
        } else if next == CR as i32 || next == LF as i32 {
            let ch = self.reader.read()?;
            self.read_end_of_line(ch)?;
            token.token_type = TokenType::EoRecord;
            token.is_ready = true;
            self.is_last_token_delimiter = false;
        } else if self.is_delimiter_peek(next)? {
            // Consume the delimiter
            let delim_len = self.format.delimiter_chars().len();
            for _ in 0..delim_len {
                self.reader.read()?;
            }
            self.is_last_token_delimiter = true;
            token.token_type = TokenType::Token;
            token.is_ready = true;
        } else {
            // Trailing garbage after close quote — treat as end of token
            token.token_type = TokenType::Token;
            token.is_ready = true;
        }

        Ok(())
    }

    /// Returns whether `ch` is the start of a comment.
    pub fn is_comment_start(&self, ch: i32) -> bool {
        self.format.is_comment_marker_set()
            && self.format.comment_marker().map_or(false, |c| c as i32 == ch)
    }

    /// Returns whether `ch` signals end of file.
    pub fn is_end_of_file(&self, ch: i32) -> bool {
        ch == EOF
    }

    /// Returns whether `ch` is the escape character.
    pub fn is_escape(&self, ch: i32) -> bool {
        self.format.is_escape_char_set()
            && self.format.escape_char().map_or(false, |c| c as i32 == ch)
    }

    /// Returns whether `ch` is the quote character.
    pub fn is_quote_char(&self, ch: i32) -> bool {
        self.format.is_quote_char_set()
            && self.format.quote_char().map_or(false, |c| c as i32 == ch)
    }

    /// Returns whether `ch` is the start of a line (last char was CR/LF/UNDEFINED/EOF).
    pub fn is_start_of_line(&self, ch: i32) -> bool {
        ch == CR as i32 || ch == LF as i32 || ch == UNDEFINED || ch == EOF
    }

    /// Returns whether `ch` is the delimiter (or start of multi-char delimiter).
    pub fn is_delimiter(&mut self, ch: i32) -> Result<bool> {
        self.is_delimiter_char(ch)
    }

    /// Reads an end-of-line sequence, returning true if one was consumed.
    /// `ch` is the CR or LF that was already read.
    pub fn read_end_of_line(&mut self, ch: i32) -> Result<bool> {
        if ch == CR as i32 {
            // Record first EOL
            let next = self.reader.peek()?;
            if next == LF as i32 {
                self.reader.read()?;
                if self.first_eol.is_none() {
                    self.first_eol = Some("\r\n".to_string());
                }
            } else {
                if self.first_eol.is_none() {
                    self.first_eol = Some("\r".to_string());
                }
            }
            Ok(true)
        } else if ch == LF as i32 {
            if self.first_eol.is_none() {
                self.first_eol = Some("\n".to_string());
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Closes the underlying reader.
    pub fn close(&mut self) -> Result<()> {
        self.reader.close();
        Ok(())
    }

    // ── private helpers ────────────────────────────────────────────────────────

    /// Check if `ch` matches the start of the delimiter (single char check for single-char delimiter,
    /// or multi-char lookahead for multi-char delimiter).
    fn is_delimiter_char(&mut self, ch: i32) -> Result<bool> {
        let delim = self.format.delimiter_chars();
        if delim.is_empty() {
            return Ok(false);
        }
        if ch != delim[0] as i32 {
            return Ok(false);
        }
        if delim.len() == 1 {
            return Ok(true);
        }
        // Multi-char delimiter: peek ahead
        let mut buf = vec![0i32; delim.len() - 1];
        let peeked = self.reader.peek_buf(&mut buf)?;
        if peeked < delim.len() - 1 {
            return Ok(false);
        }
        for i in 0..delim.len() - 1 {
            if buf[i] != delim[i + 1] as i32 {
                return Ok(false);
            }
        }
        // Consume the remaining delimiter chars
        for _ in 1..delim.len() {
            self.reader.read()?;
        }
        Ok(true)
    }

    /// Like is_delimiter_char but only peeks (does not consume).
    fn is_delimiter_peek(&mut self, ch: i32) -> Result<bool> {
        let delim = self.format.delimiter_chars();
        if delim.is_empty() {
            return Ok(false);
        }
        if ch != delim[0] as i32 {
            return Ok(false);
        }
        if delim.len() == 1 {
            return Ok(true);
        }
        // For multi-char delimiter, we'd need to peek further — simplified: check first char only
        Ok(true)
    }
}

fn is_whitespace(ch: i32) -> bool {
    if ch < 0 { return false; }
    match char::from_u32(ch as u32) {
        Some(c) => c.is_whitespace() && c != '\n' && c != '\r',
        None => false,
    }
}
