use std::io::Read;
use crate::constants::{CR, LF, UNDEFINED};
use crate::error::{CsvError, Result};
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

        // Skip leading whitespace if ignoreSurroundingSpaces.
        // Important: isDelimiter has side effects for multi-char delimiters (consumes chars),
        // so we use a `delimiter_found` flag to avoid calling it twice — mirroring Java Lexer.
        let mut delimiter_found = false;
        if self.format.is_ignore_surrounding_spaces() {
            while is_whitespace(ch) {
                if self.is_delimiter_char(ch)? {
                    delimiter_found = true;
                    break;
                }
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
            } else if delimiter_found || self.is_delimiter_char(ch)? {
                // Delimiter: token ends here. delimiter_found prevents double-consumption.
                delimiter_found = false;
                self.is_last_token_delimiter = true;
                token.token_type = TokenType::Token;
                token.is_ready = true;
                break;
            } else if self.format.is_quote_char_set()
                && ch == self.format.quote_char().unwrap() as i32
            {
                // Quoted token
                self.parse_encapsulated_token(token)?;
                break;
            } else if self.format.is_escape_char_set()
                && ch == self.format.escape_char().unwrap() as i32
            {
                // Escaped char in unquoted context
                self.append_next_escaped_char_to_token(token)?;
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

    /// Parses an encapsulated (quoted) token. Called after the opening quote is already consumed.
    /// Mirrors Java Lexer.parseEncapsulatedToken.
    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<()> {
        token.is_quoted = true;
        let quote = self.format.quote_char().unwrap();

        loop {
            let ch = self.reader.read()?;

            if ch == EOF {
                if self.format.is_lenient_eof() {
                    token.token_type = TokenType::Eof;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(CsvError::Parse(
                    "EOF reached before encapsulated token finished".to_string(),
                ));
            }

            let c = match char::from_u32(ch as u32) {
                Some(c) => c,
                None => continue,
            };

            if c == quote {
                // Could be end-of-quote or doubled quote
                let next = self.reader.peek()?;
                if next == quote as i32 {
                    // Doubled quote → one literal quote
                    self.reader.read()?;
                    token.content.push(quote);
                } else {
                    // End of quoted field — read trailing chars
                    self.read_after_encapsulator(token)?;
                    return Ok(());
                }
            } else if self.format.is_escape_char_set()
                && c == self.format.escape_char().unwrap()
                && c != quote
            {
                // Escape inside quoted field
                self.append_next_escaped_char_to_token(token)?;
            } else {
                token.content.push(c);
            }
        }
    }

    /// Reads characters after the closing encapsulator until delimiter/EOL/EOF.
    /// Handles trailingData flag and whitespace.
    fn read_after_encapsulator(&mut self, token: &mut Token) -> Result<()> {
        let trailing_data = self.format.is_trailing_data();
        loop {
            let ch = self.reader.read()?;

            if ch == EOF {
                token.token_type = TokenType::Eof;
                token.is_ready = true;
                self.is_last_token_delimiter = false;
                return Ok(());
            } else if ch == CR as i32 || ch == LF as i32 {
                self.read_end_of_line(ch)?;
                token.token_type = TokenType::EoRecord;
                token.is_ready = true;
                self.is_last_token_delimiter = false;
                return Ok(());
            } else if self.is_delimiter_char(ch)? {
                self.is_last_token_delimiter = true;
                token.token_type = TokenType::Token;
                token.is_ready = true;
                return Ok(());
            } else if trailing_data {
                if let Some(c) = char::from_u32(ch as u32) {
                    token.content.push(c);
                }
            } else {
                // Non-whitespace after encapsulator with trailingData=false → error
                let c = char::from_u32(ch as u32).unwrap_or('\0');
                if !c.is_whitespace() {
                    return Err(CsvError::Parse(format!(
                        "Invalid character '{}' between encapsulated token and delimiter",
                        c
                    )));
                }
                // Whitespace is silently ignored when trailingData=false
            }
        }
    }

    /// Appends the next escaped character to the token content.
    /// Mirrors Java Lexer.appendNextEscapedCharacterToToken.
    fn append_next_escaped_char_to_token(&mut self, token: &mut Token) -> Result<()> {
        if self.is_escape_delimiter()? {
            // Append the full delimiter as a literal
            for dc in self.format.delimiter_chars() {
                token.content.push(dc);
            }
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                // Unknown escape: append escape char + the char that followed
                let escape_char = self.format.escape_char().unwrap();
                token.content.push(escape_char);
                let last = self.reader.get_last_char();
                if let Some(c) = char::from_u32(last as u32) {
                    token.content.push(c);
                }
            } else if let Some(c) = char::from_u32(unescaped as u32) {
                token.content.push(c);
            }
        }
        Ok(())
    }

    /// Reads and interprets the character after an escape character.
    /// Mirrors Java Lexer.readEscape.
    /// Returns the unescaped char, or EOF to indicate "unknown escape" (caller appends escape+char).
    /// Returns Err on EOF following escape.
    fn read_escape(&mut self) -> Result<i32> {
        let ch = self.reader.read()?;
        match ch {
            x if x == 'r' as i32 => Ok(CR as i32),
            x if x == 'n' as i32 => Ok(LF as i32),
            x if x == 't' as i32 => Ok('\t' as i32),
            x if x == 'b' as i32 => Ok('\x08' as i32),
            x if x == 'f' as i32 => Ok('\x0C' as i32),
            x if x == CR as i32
                || x == LF as i32
                || x == '\t' as i32
                || x == '\x08' as i32
                || x == '\x0C' as i32 =>
            {
                Ok(ch)
            }
            EOF => Err(CsvError::Parse(
                "EOF while processing escape sequence".to_string(),
            )),
            _ => {
                let c = char::from_u32(ch as u32).unwrap_or('\0');
                let is_meta = Some(c) == self.format.escape_char()
                    || Some(c) == self.format.quote_char()
                    || Some(c) == self.format.comment_marker();
                if is_meta {
                    Ok(ch)
                } else {
                    // Unknown escape — signal caller to append escape+char
                    Ok(EOF)
                }
            }
        }
    }

    /// Tests if the next characters form an escaped multi-char delimiter.
    /// For example, with delimiter "[|]" and escape '!', returns true for "![!|!]".
    /// Consumes the chars if it returns true.
    /// Mirrors Java Lexer.isEscapeDelimiter.
    fn is_escape_delimiter(&mut self) -> Result<bool> {
        let delim = self.format.delimiter_chars();
        if delim.is_empty() {
            return Ok(false);
        }
        // buf_size = 2*(n-1)+1 = 2*n-1 chars: delim[0], escape, delim[1], escape, delim[2], ...
        let buf_size = 2 * delim.len() - 1;
        let mut buf = vec![0i32; buf_size];
        let peeked = self.reader.peek_buf(&mut buf)?;
        if peeked < buf_size {
            return Ok(false);
        }
        // Check buf[0] == delim[0]
        if buf[0] != delim[0] as i32 {
            return Ok(false);
        }
        // For multi-char delimiter, check interleaved escape+delim chars
        if let Some(escape) = self.format.escape_char() {
            for i in 1..delim.len() {
                if buf[2 * i - 1] != escape as i32 || buf[2 * i] != delim[i] as i32 {
                    return Ok(false);
                }
            }
        } else if delim.len() > 1 {
            return Ok(false);
        }
        // Consume the buffer
        for _ in 0..buf_size {
            self.reader.read()?;
        }
        Ok(true)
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
}

fn is_whitespace(ch: i32) -> bool {
    if ch < 0 { return false; }
    match char::from_u32(ch as u32) {
        Some(c) => c.is_whitespace() && c != '\n' && c != '\r',
        None => false,
    }
}
