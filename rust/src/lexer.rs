//! Lexical analyzer — direct port of `org.apache.commons.csv.Lexer`.
//!
//! Tokenizes an [`ExtendedBufferedReader`] into [`Token`]s according to the
//! rules of a [`CsvFormat`]: delimiter, quote, escape, comment marker, record
//! separators, surrounding-space trimming and empty-line skipping. Preserves
//! the exact RFC 4180 / quoting / escaping semantics of the Java reference.

use std::io::BufRead;

use crate::constants::{self, CR, LF, UNDEFINED};
use crate::csv_exception::CsvError;
use crate::csv_format::CsvFormat;
use crate::extended_buffered_reader::ExtendedBufferedReader;
use crate::io_utils::EOF;
use crate::token::{Token, Type};

type Result<T> = std::result::Result<T, CsvError>;

/// Lexical analyzer over an [`ExtendedBufferedReader`].
pub(crate) struct Lexer<R: BufRead> {
    delimiter: Vec<char>,
    /// Scratch buffer for peeking the trailing chars of a multi-char delimiter.
    delimiter_buf: Vec<char>,
    /// Scratch buffer for peeking an escaped multi-char delimiter.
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
}

/// Maps a Java `char` (as i32) or the "not present" state to a sentinel.
/// Mirrors `Lexer.nullToDisabled`.
fn null_to_disabled(c: Option<char>) -> i32 {
    match c {
        None => UNDEFINED,
        Some(ch) => ch as i32,
    }
}

/// Mirrors `Character.isWhitespace((char) ch)` for the code points a CSV lexer
/// can encounter. Guards against negative sentinels (EOF/UNDEFINED).
fn is_whitespace(ch: i32) -> bool {
    if ch < 0 {
        return false;
    }
    match char::from_u32(ch as u32) {
        Some(c) => c.is_whitespace(),
        None => false,
    }
}

fn to_char(ch: i32) -> char {
    char::from_u32(ch as u32).unwrap_or('\u{FFFD}')
}

impl<R: BufRead> Lexer<R> {
    pub(crate) fn new(format: &CsvFormat, reader: ExtendedBufferedReader<R>) -> Self {
        let delimiter = format.get_delimiter_char_array();
        let delimiter_len = delimiter.len();
        Lexer {
            delimiter_buf: vec!['\0'; delimiter_len - 1],
            escape_delimiter_buf: vec!['\0'; 2 * delimiter_len - 1],
            delimiter,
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
        }
    }

    // --- bulk peek helper (Java: ExtendedBufferedReader.peek(char[])) --------

    /// Fills `buf` with the next chars without consuming them, leaving `'\0'`
    /// where the stream ends early. Emulates Java's bulk `peek(char[])` using
    /// mark/reset since the Rust reader only exposes a single-char `peek`.
    fn peek_into(&mut self, buf: &mut [char]) -> Result<()> {
        for slot in buf.iter_mut() {
            *slot = '\0';
        }
        self.reader.mark();
        for slot in buf.iter_mut() {
            let c = self.reader.read()?;
            if c == EOF {
                break;
            }
            *slot = to_char(c);
        }
        self.reader.reset()?;
        Ok(())
    }

    // --- accessors -----------------------------------------------------------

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

    // --- predicates ----------------------------------------------------------

    pub(crate) fn is_comment_start(&self, ch: i32) -> bool {
        ch == self.comment_start
    }

    /// Tests whether the next characters constitute a delimiter. Consumes the
    /// trailing characters of a multi-character delimiter as a side effect.
    pub(crate) fn is_delimiter(&mut self, ch: i32) -> Result<bool> {
        self.is_last_token_delimiter = false;
        if ch != self.delimiter[0] as i32 {
            return Ok(false);
        }
        if self.delimiter.len() == 1 {
            self.is_last_token_delimiter = true;
            return Ok(true);
        }
        let mut buf = std::mem::take(&mut self.delimiter_buf);
        self.peek_into(&mut buf)?;
        for i in 0..buf.len() {
            if buf[i] != self.delimiter[i + 1] {
                self.delimiter_buf = buf;
                return Ok(false);
            }
        }
        let len = buf.len();
        let count = self.reader.read_chars(&mut buf, 0, len)?;
        self.delimiter_buf = buf;
        self.is_last_token_delimiter = count != EOF;
        Ok(self.is_last_token_delimiter)
    }

    pub(crate) fn is_end_of_file(&self, ch: i32) -> bool {
        ch == EOF
    }

    pub(crate) fn is_escape(&self, ch: i32) -> bool {
        ch == self.escape
    }

    /// Tests whether the next chars constitute an escaped delimiter, e.g. for
    /// delimiter `[|]` and escape `!`, whether they are `![!|!]`.
    pub(crate) fn is_escape_delimiter(&mut self) -> Result<bool> {
        let mut buf = std::mem::take(&mut self.escape_delimiter_buf);
        self.peek_into(&mut buf)?;
        if buf[0] != self.delimiter[0] {
            self.escape_delimiter_buf = buf;
            return Ok(false);
        }
        for i in 1..self.delimiter.len() {
            if buf[2 * i] != self.delimiter[i] || buf[2 * i - 1] as i32 != self.escape {
                self.escape_delimiter_buf = buf;
                return Ok(false);
            }
        }
        let len = buf.len();
        let count = self.reader.read_chars(&mut buf, 0, len)?;
        self.escape_delimiter_buf = buf;
        Ok(count != EOF)
    }

    fn is_meta_char(&self, ch: i32) -> bool {
        ch == self.escape || ch == self.quote_char || ch == self.comment_start
    }

    pub(crate) fn is_quote_char(&self, ch: i32) -> bool {
        ch == self.quote_char
    }

    /// Tests if the character represents the start of a line (CR, LF, or start
    /// of file / UNDEFINED).
    pub(crate) fn is_start_of_line(&self, ch: i32) -> bool {
        ch == LF as i32 || ch == CR as i32 || ch == UNDEFINED
    }

    // --- escape handling -----------------------------------------------------

    fn append_next_escaped_character_to_token(&mut self, token: &mut Token) -> Result<()> {
        if self.is_escape_delimiter()? {
            for &c in &self.delimiter {
                token.content.push(c);
            }
        } else {
            let unescaped = self.read_escape()?;
            if unescaped == EOF {
                token.content.push(to_char(self.escape));
                token.content.push(to_char(self.reader.get_last_char()));
            } else {
                token.content.push(to_char(unescaped));
            }
        }
        Ok(())
    }

    // --- main tokenizer ------------------------------------------------------

    /// Reads the next token into `token`. The caller must have reset `token`.
    pub(crate) fn next_token(&mut self, token: &mut Token) -> Result<()> {
        let mut last_char = self.reader.get_last_char();
        let mut c = self.reader.read()?;
        let mut eol = self.read_end_of_line(c)?;

        if self.ignore_empty_lines {
            while eol && self.is_start_of_line(last_char) {
                last_char = c;
                c = self.reader.read()?;
                eol = self.read_end_of_line(c)?;
                if self.is_end_of_file(c) {
                    token.token_type = Type::Eof;
                    return Ok(());
                }
            }
        }

        if self.is_end_of_file(last_char)
            || !self.is_last_token_delimiter && self.is_end_of_file(c)
        {
            token.token_type = Type::Eof;
            return Ok(());
        }

        if self.is_start_of_line(last_char) && self.is_comment_start(c) {
            match self.reader.read_line()? {
                None => {
                    token.token_type = Type::Eof;
                    return Ok(());
                }
                Some(line) => {
                    let comment = CsvFormat::trim_str(&line);
                    token.content.push_str(comment);
                    token.token_type = Type::Comment;
                    return Ok(());
                }
            }
        }

        while token.token_type == Type::Invalid {
            let mut delimiter = false;
            if self.ignore_surrounding_spaces {
                while is_whitespace(c) && !eol {
                    if self.is_delimiter(c)? {
                        delimiter = true;
                        break;
                    }
                    c = self.reader.read()?;
                    eol = self.read_end_of_line(c)?;
                }
            }

            if delimiter || self.is_delimiter(c)? {
                token.token_type = Type::Token;
            } else if eol {
                token.token_type = Type::EoRecord;
            } else if self.is_quote_char(c) {
                self.parse_encapsulated_token(token)?;
            } else if self.is_end_of_file(c) {
                token.token_type = Type::Eof;
                token.is_ready = true;
            } else {
                self.parse_simple_token(token, c)?;
            }
        }
        Ok(())
    }

    fn parse_encapsulated_token(&mut self, token: &mut Token) -> Result<()> {
        token.is_quoted = true;
        let start_line_number = self.get_current_line_number();
        loop {
            let mut c = self.reader.read()?;
            if self.is_quote_char(c) {
                let peeked = self.reader.peek()?;
                if self.is_quote_char(peeked) {
                    // doubled encapsulator -> single encapsulator
                    c = self.reader.read()?;
                    token.content.push(to_char(c));
                } else {
                    // end mark reached: skip whitespace up to the delimiter
                    loop {
                        c = self.reader.read()?;
                        if self.is_delimiter(c)? {
                            token.token_type = Type::Token;
                            return Ok(());
                        }
                        if self.is_end_of_file(c) {
                            token.token_type = Type::Eof;
                            token.is_ready = true;
                            return Ok(());
                        }
                        if self.read_end_of_line(c)? {
                            token.token_type = Type::EoRecord;
                            return Ok(());
                        }
                        if self.trailing_data {
                            token.content.push(to_char(c));
                        } else if !is_whitespace(c) {
                            return Err(CsvError::parse(format!(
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
                    token.token_type = Type::Eof;
                    token.is_ready = true;
                    return Ok(());
                }
                return Err(CsvError::parse(format!(
                    "(startline {}) EOF reached before encapsulated token finished",
                    start_line_number
                )));
            } else {
                token.content.push(to_char(c));
            }
        }
    }

    fn parse_simple_token(&mut self, token: &mut Token, ch: i32) -> Result<()> {
        let mut cur = ch;
        loop {
            if self.read_end_of_line(cur)? {
                token.token_type = Type::EoRecord;
                break;
            }
            if self.is_end_of_file(cur) {
                token.token_type = Type::Eof;
                token.is_ready = true;
                break;
            }
            if self.is_delimiter(cur)? {
                token.token_type = Type::Token;
                break;
            }
            if self.is_escape(cur) {
                self.append_next_escaped_character_to_token(token)?;
            } else {
                token.content.push(to_char(cur));
            }
            cur = self.reader.read()?;
        }

        if self.ignore_surrounding_spaces {
            trim_trailing_spaces(&mut token.content);
        }
        Ok(())
    }

    /// Greedily accepts `\n`, `\r`, and `\r\n`, consuming the second control
    /// character silently. Records the first EOL style encountered.
    pub(crate) fn read_end_of_line(&mut self, ch: i32) -> Result<bool> {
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

    /// Handles an escape sequence; the escape char has just been read.
    pub(crate) fn read_escape(&mut self) -> Result<i32> {
        let ch = self.reader.read()?;
        if ch == 'r' as i32 {
            return Ok(CR as i32);
        }
        if ch == 'n' as i32 {
            return Ok(LF as i32);
        }
        if ch == 't' as i32 {
            return Ok(constants::TAB as i32);
        }
        if ch == 'b' as i32 {
            return Ok(constants::BACKSPACE as i32);
        }
        if ch == 'f' as i32 {
            return Ok(constants::FF as i32);
        }
        if ch == CR as i32
            || ch == LF as i32
            || ch == constants::FF as i32
            || ch == constants::TAB as i32
            || ch == constants::BACKSPACE as i32
        {
            return Ok(ch);
        }
        if ch == EOF {
            return Err(CsvError::parse("EOF while processing escape sequence"));
        }
        if self.is_meta_char(ch) {
            return Ok(ch);
        }
        Ok(EOF)
    }
}

/// Mirrors `Lexer.trimTrailingSpaces`: strips trailing whitespace chars.
fn trim_trailing_spaces(buffer: &mut String) {
    let trimmed_len = buffer.trim_end_matches(|c: char| c.is_whitespace()).len();
    buffer.truncate(trimmed_len);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;

    fn lexer_for(fmt: &CsvFormat, input: &str) -> Lexer<BufReader<std::io::Cursor<Vec<u8>>>> {
        let reader = ExtendedBufferedReader::new(BufReader::new(std::io::Cursor::new(
            input.as_bytes().to_vec(),
        )));
        Lexer::new(fmt, reader)
    }

    /// Collects all tokens as (type, content) pairs, stopping at EOF.
    fn tokenize(fmt: &CsvFormat, input: &str) -> Vec<(Type, String)> {
        let mut lexer = lexer_for(fmt, input);
        let mut out = Vec::new();
        loop {
            let mut token = Token::new();
            lexer.next_token(&mut token).unwrap();
            out.push((token.token_type, token.content.clone()));
            if token.token_type == Type::Eof {
                break;
            }
        }
        out
    }

    fn default_fmt() -> CsvFormat {
        CsvFormat::default_format()
    }

    // --- basic tokenization --------------------------------------------------

    #[test]
    fn single_token() {
        let toks = tokenize(&default_fmt(), "hello");
        assert_eq!(toks[0], (Type::Eof, "hello".to_string()));
    }

    #[test]
    fn two_fields_one_record() {
        let toks = tokenize(&default_fmt(), "a,b");
        assert_eq!(toks[0], (Type::Token, "a".to_string()));
        assert_eq!(toks[1], (Type::Eof, "b".to_string()));
    }

    #[test]
    fn record_then_record() {
        let toks = tokenize(&default_fmt(), "a,b\nc,d");
        assert_eq!(toks[0], (Type::Token, "a".to_string()));
        assert_eq!(toks[1], (Type::EoRecord, "b".to_string()));
        assert_eq!(toks[2], (Type::Token, "c".to_string()));
        assert_eq!(toks[3], (Type::Eof, "d".to_string()));
    }

    #[test]
    fn empty_field_between_delimiters() {
        let toks = tokenize(&default_fmt(), "a,,b");
        assert_eq!(toks[0], (Type::Token, "a".to_string()));
        assert_eq!(toks[1], (Type::Token, "".to_string()));
        assert_eq!(toks[2], (Type::Eof, "b".to_string()));
    }

    #[test]
    fn trailing_delimiter_yields_empty_eof() {
        // "a," -> TOKEN(a) then EORECORD/EOF empty. Last char is delimiter so
        // an empty trailing field is produced.
        let toks = tokenize(&default_fmt(), "a,");
        assert_eq!(toks[0], (Type::Token, "a".to_string()));
        assert_eq!(toks[1].0, Type::Eof);
        assert_eq!(toks[1].1, "");
    }

    // --- line endings --------------------------------------------------------

    #[test]
    fn crlf_is_one_eol() {
        let toks = tokenize(&CsvFormat::rfc4180(), "a\r\nb");
        assert_eq!(toks[0], (Type::EoRecord, "a".to_string()));
        assert_eq!(toks[1], (Type::Eof, "b".to_string()));
    }

    #[test]
    fn cr_alone_is_eol() {
        let toks = tokenize(&CsvFormat::rfc4180(), "a\rb");
        assert_eq!(toks[0], (Type::EoRecord, "a".to_string()));
        assert_eq!(toks[1], (Type::Eof, "b".to_string()));
    }

    #[test]
    fn first_eol_records_crlf() {
        let mut lexer = lexer_for(&CsvFormat::rfc4180(), "a\r\nb");
        let mut t = Token::new();
        lexer.next_token(&mut t).unwrap();
        assert_eq!(lexer.get_first_eol(), Some("\r\n"));
    }

    #[test]
    fn first_eol_records_lf() {
        let mut lexer = lexer_for(&CsvFormat::rfc4180(), "a\nb");
        let mut t = Token::new();
        lexer.next_token(&mut t).unwrap();
        assert_eq!(lexer.get_first_eol(), Some("\n"));
    }

    // --- empty lines ---------------------------------------------------------

    #[test]
    fn ignore_empty_lines_skips_blank_lines() {
        // default format ignores empty lines
        let toks = tokenize(&default_fmt(), "a\n\n\nb");
        assert_eq!(toks[0], (Type::EoRecord, "a".to_string()));
        assert_eq!(toks[1], (Type::Eof, "b".to_string()));
    }

    #[test]
    fn rfc4180_does_not_skip_empty_lines() {
        // RFC4180 keeps empty lines: leading blank line yields an EORECORD("")
        let toks = tokenize(&CsvFormat::rfc4180(), "\na");
        assert_eq!(toks[0], (Type::EoRecord, "".to_string()));
        assert_eq!(toks[1], (Type::Eof, "a".to_string()));
    }

    #[test]
    fn empty_input_is_eof() {
        let toks = tokenize(&default_fmt(), "");
        assert_eq!(toks[0].0, Type::Eof);
        assert_eq!(toks[0].1, "");
    }

    // --- quoting -------------------------------------------------------------

    #[test]
    fn quoted_token() {
        let toks = tokenize(&default_fmt(), "\"abc\"");
        assert_eq!(toks[0].0, Type::Eof);
        assert_eq!(toks[0].1, "abc");
    }

    #[test]
    fn quoted_token_with_delimiter_inside() {
        let toks = tokenize(&default_fmt(), "\"a,b\",c");
        assert_eq!(toks[0], (Type::Token, "a,b".to_string()));
        assert_eq!(toks[1], (Type::Eof, "c".to_string()));
    }

    #[test]
    fn quoted_token_with_newline_inside() {
        let toks = tokenize(&default_fmt(), "\"a\nb\",c");
        assert_eq!(toks[0], (Type::Token, "a\nb".to_string()));
        assert_eq!(toks[1], (Type::Eof, "c".to_string()));
    }

    #[test]
    fn doubled_quote_inside_quoted_token() {
        let toks = tokenize(&default_fmt(), "\"a\"\"b\"");
        assert_eq!(toks[0].0, Type::Eof);
        assert_eq!(toks[0].1, "a\"b");
    }

    #[test]
    fn quoted_token_is_marked_quoted() {
        let mut lexer = lexer_for(&default_fmt(), "\"x\"");
        let mut t = Token::new();
        lexer.next_token(&mut t).unwrap();
        assert!(t.is_quoted);
    }

    #[test]
    fn quoted_then_eol() {
        let toks = tokenize(&CsvFormat::rfc4180(), "\"a\"\nb");
        assert_eq!(toks[0], (Type::EoRecord, "a".to_string()));
        assert_eq!(toks[1], (Type::Eof, "b".to_string()));
    }

    #[test]
    fn unterminated_quote_is_error() {
        let mut lexer = lexer_for(&CsvFormat::rfc4180(), "\"abc");
        let mut t = Token::new();
        let res = lexer.next_token(&mut t);
        assert!(res.is_err());
        assert!(matches!(res.unwrap_err(), CsvError::Parse(_)));
    }

    #[test]
    fn unterminated_quote_lenient_eof_ok() {
        let fmt = CsvFormat::builder()
            .set_ignore_empty_lines(false)
            .set_lenient_eof(true)
            .build()
            .unwrap();
        let mut lexer = lexer_for(&fmt, "\"abc");
        let mut t = Token::new();
        lexer.next_token(&mut t).unwrap();
        assert_eq!(t.token_type, Type::Eof);
        assert_eq!(t.content, "abc");
    }

    #[test]
    fn invalid_char_after_closing_quote_is_error() {
        // Default format does not allow trailing data after closing quote.
        let mut lexer = lexer_for(&default_fmt(), "\"a\"x");
        let mut t = Token::new();
        let res = lexer.next_token(&mut t);
        assert!(res.is_err());
    }

    #[test]
    fn trailing_data_after_closing_quote_kept_when_enabled() {
        // Excel format has trailing_data=true.
        let toks = tokenize(&CsvFormat::excel(), "\"a\"x,b");
        assert_eq!(toks[0], (Type::Token, "ax".to_string()));
        assert_eq!(toks[1].1, "b");
    }

    // --- escaping ------------------------------------------------------------

    #[test]
    fn escaped_delimiter_in_simple_token() {
        // MySQL uses backslash escape, tab delimiter, no quote.
        let fmt = CsvFormat::mysql();
        // escaped tab \<TAB> -> literal tab in content; a real tab separates.
        let toks = tokenize(&fmt, "a\\\tb\tc");
        assert_eq!(toks[0], (Type::Token, "a\tb".to_string()));
        assert_eq!(toks[1].1, "c");
    }

    #[test]
    fn escape_n_becomes_newline() {
        let fmt = CsvFormat::mysql();
        let toks = tokenize(&fmt, "a\\nb");
        assert_eq!(toks[0].1, "a\nb");
    }

    #[test]
    fn escape_r_t_b_f() {
        let fmt = CsvFormat::mysql();
        let toks = tokenize(&fmt, "\\r\\t\\b\\f");
        assert_eq!(toks[0].1, "\r\t\u{08}\u{0C}");
    }

    #[test]
    fn escape_of_unknown_char_keeps_escape_and_char() {
        // Backslash followed by 'x' (not a recognized escape, not a meta char):
        // Java appends escape char + the following char.
        let fmt = CsvFormat::mysql();
        let toks = tokenize(&fmt, "a\\xb");
        assert_eq!(toks[0].1, "a\\xb");
    }

    #[test]
    fn escape_eof_is_error() {
        let fmt = CsvFormat::mysql();
        let mut lexer = lexer_for(&fmt, "a\\");
        let mut t = Token::new();
        let res = lexer.next_token(&mut t);
        assert!(res.is_err());
    }

    // --- comments ------------------------------------------------------------

    #[test]
    fn comment_line() {
        let fmt = CsvFormat::builder()
            .set_comment_marker(Some('#'))
            .unwrap()
            .build()
            .unwrap();
        let toks = tokenize(&fmt, "# hello\na");
        assert_eq!(toks[0], (Type::Comment, "hello".to_string()));
        assert_eq!(toks[1], (Type::Eof, "a".to_string()));
    }

    #[test]
    fn hash_not_comment_when_not_start_of_line() {
        let fmt = CsvFormat::builder()
            .set_comment_marker(Some('#'))
            .unwrap()
            .build()
            .unwrap();
        // '#' after a delimiter is not a comment start (only at start of line).
        let toks = tokenize(&fmt, "a,#b");
        assert_eq!(toks[0], (Type::Token, "a".to_string()));
        assert_eq!(toks[1], (Type::Eof, "#b".to_string()));
    }

    // --- surrounding spaces --------------------------------------------------

    #[test]
    fn ignore_surrounding_spaces_trims() {
        // TDF has ignore_surrounding_spaces=true, tab delimiter.
        let fmt = CsvFormat::tdf();
        let toks = tokenize(&fmt, "  a  \t  b  ");
        assert_eq!(toks[0], (Type::Token, "a".to_string()));
        assert_eq!(toks[1], (Type::Eof, "b".to_string()));
    }

    #[test]
    fn spaces_kept_when_not_ignoring() {
        let toks = tokenize(&default_fmt(), "  a  ,b");
        assert_eq!(toks[0], (Type::Token, "  a  ".to_string()));
    }

    // --- multi-char delimiter ------------------------------------------------

    #[test]
    fn multi_char_delimiter() {
        let fmt = CsvFormat::builder()
            .set_delimiter("||".to_owned())
            .unwrap()
            .build()
            .unwrap();
        let toks = tokenize(&fmt, "a||b||c");
        assert_eq!(toks[0], (Type::Token, "a".to_string()));
        assert_eq!(toks[1], (Type::Token, "b".to_string()));
        assert_eq!(toks[2], (Type::Eof, "c".to_string()));
    }

    #[test]
    fn multi_char_delimiter_partial_not_split() {
        // A single '|' followed by a non-'|' char is not a delimiter.
        let fmt = CsvFormat::builder()
            .set_delimiter("||".to_owned())
            .unwrap()
            .build()
            .unwrap();
        let toks = tokenize(&fmt, "a|b||c");
        assert_eq!(toks[0], (Type::Token, "a|b".to_string()));
        assert_eq!(toks[1], (Type::Eof, "c".to_string()));
    }

    // --- position / line number ----------------------------------------------

    #[test]
    fn line_number_tracks_records() {
        let mut lexer = lexer_for(&CsvFormat::rfc4180(), "a\nb\nc");
        let mut t = Token::new();
        lexer.next_token(&mut t).unwrap(); // "a" EORECORD
        assert_eq!(lexer.get_current_line_number(), 1);
        let mut t2 = Token::new();
        lexer.next_token(&mut t2).unwrap(); // "b" EORECORD
        assert_eq!(lexer.get_current_line_number(), 2);
    }

    #[test]
    fn character_position_advances() {
        let mut lexer = lexer_for(&default_fmt(), "ab,cd");
        let mut t = Token::new();
        lexer.next_token(&mut t).unwrap(); // consumes "ab,"
        assert_eq!(lexer.get_character_position(), 3);
    }

    // --- unicode -------------------------------------------------------------

    #[test]
    fn unicode_content() {
        let toks = tokenize(&default_fmt(), "café,😀");
        assert_eq!(toks[0], (Type::Token, "café".to_string()));
        assert_eq!(toks[1], (Type::Eof, "😀".to_string()));
    }
}
