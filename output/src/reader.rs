//! ExtendedBufferedReader — buffered char reader with lookahead and position/line tracking.
//!
//! Faithful port of `ExtendedBufferedReader.java`.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read};

use crate::constants::{CR, LF, UNDEFINED};

/// Sentinel for end-of-file (mirrors IOUtils.EOF = -1).
pub const EOF: i32 = -1;

// ── Charset encoder for byte tracking ──────────────────────────────────────

/// Which charset variant to use for byte tracking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charset {
    /// UTF-8: 1–4 bytes per scalar. No BOM per character.
    Utf8,
    /// UTF-16BE: 2 bytes (BMP) or 4 bytes (supplementary). No per-char BOM.
    Utf16Be,
    /// UTF-16LE: 2 bytes (BMP) or 4 bytes (supplementary). No per-char BOM.
    Utf16Le,
    /// UTF-16 (with BOM on every encode call). bomLength = 2.
    Utf16,
    /// ISO-8859-1 / Latin-1: 1 byte per char (BMP-only chars ≤ U+00FF).
    Latin1,
    /// US-ASCII: 1 byte per char (ASCII range).
    Ascii,
    /// UTF-32BE: 4 bytes per scalar. No per-char BOM.
    Utf32Be,
    /// UTF-32LE: 4 bytes per scalar. No per-char BOM.
    Utf32Le,
}

impl Charset {
    /// Parses a charset name (case-insensitive) to a `Charset` variant.
    /// Returns `None` if the name is not recognised.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "utf-8" | "utf8" => Some(Charset::Utf8),
            "utf-16be" | "utf16be" => Some(Charset::Utf16Be),
            "utf-16le" | "utf16le" => Some(Charset::Utf16Le),
            "utf-16" | "utf16" => Some(Charset::Utf16),
            "iso-8859-1" | "iso8859-1" | "latin-1" | "latin1" | "iso_8859_1" => {
                Some(Charset::Latin1)
            }
            "us-ascii" | "ascii" => Some(Charset::Ascii),
            "utf-32be" | "utf32be" => Some(Charset::Utf32Be),
            "utf-32le" | "utf32le" => Some(Charset::Utf32Le),
            _ => None,
        }
    }

    /// The BOM length (bytes) that the charset prepends per encode call.
    /// Mirrors Java's `measureBomLength = 2*encode('a') - encode('aa')`.
    fn bom_length(self) -> u32 {
        match self {
            // UTF-16 prepends a 2-byte BOM on every encode call in Java's CharsetEncoder.
            Charset::Utf16 => 2,
            _ => 0,
        }
    }

    /// Returns the encoded byte length of a single Unicode scalar value,
    /// analogous to Java's `getEncodedCharLength(current)`.
    ///
    /// In Rust we never have surrogate code units (our `i32` chars are full scalars),
    /// so the surrogate-pair logic from Java is not needed here.
    fn encoded_len(self, scalar: u32) -> u32 {
        let bom = self.bom_length();
        match self {
            Charset::Utf8 => {
                let c = char::from_u32(scalar).unwrap_or('\u{FFFD}');
                c.len_utf8() as u32
            }
            Charset::Utf16Be | Charset::Utf16Le | Charset::Utf16 => {
                let raw = if scalar > 0xFFFF { 4 } else { 2 };
                raw - bom
            }
            Charset::Latin1 | Charset::Ascii => 1,
            Charset::Utf32Be | Charset::Utf32Le => 4,
        }
    }
}

// ── Main struct ──────────────────────────────────────────────────────────────

/// A buffered reader that tracks position, line number, last char, and supports
/// single- and multi-char lookahead.
///
/// Line-number semantics (mirrors Java):
/// - CRLF counts as one line terminator.
/// - Lone CR or lone LF each count as one line terminator.
/// - `get_line_number()` returns `line_number + 1` while mid-line (matches Java's +1 comment).
/// - An unterminated final line is counted.
pub struct ExtendedBufferedReader<R: Read> {
    inner: BufReader<R>,
    last_char: i32,
    last_char_mark: i32,
    line_number: u64,
    line_number_mark: u64,
    position: u64,
    position_mark: u64,
    bytes_read: u64,
    bytes_read_mark: u64,
    /// Optional charset encoder for byte tracking.
    encoder: Option<Charset>,
    /// Characters saved during peek (front) or after-mark recording.
    /// Using VecDeque for O(1) pop_front.
    peeked: VecDeque<char>,
    /// When Some, we are in "marked" mode: every raw char pulled from the
    /// underlying reader is ALSO appended here so that reset() can replay.
    mark_replay: Option<Vec<char>>,
    /// Snapshot of the peeked buffer at mark() time — replayed first on reset().
    mark_peeked: Vec<char>,
}

impl<R: Read> ExtendedBufferedReader<R> {
    /// Creates a new reader without byte tracking.
    pub fn new(reader: R) -> Self {
        Self::new_with_charset(reader, None, false)
    }

    /// Creates a new reader with optional charset-based byte tracking.
    ///
    /// Mirrors Java's `ExtendedBufferedReader(Reader, Charset, boolean trackBytes)`.
    ///
    /// - `charset`: charset to use for byte counting; `None` disables byte tracking.
    /// - `track_bytes`: must be `true` AND `charset` must be `Some(...)` to enable tracking.
    pub fn new_with_charset(reader: R, charset: Option<Charset>, track_bytes: bool) -> Self {
        let encoder = if track_bytes { charset } else { None };
        Self {
            inner: BufReader::new(reader),
            last_char: UNDEFINED,
            last_char_mark: UNDEFINED,
            line_number: 0,
            line_number_mark: 0,
            position: 0,
            position_mark: 0,
            bytes_read: 0,
            bytes_read_mark: 0,
            encoder,
            peeked: VecDeque::new(),
            mark_replay: None,
            mark_peeked: Vec::new(),
        }
    }

    // ── Raw next-char from underlying stream ────────────────────────────────

    /// Pull the next char from the peeked buffer or the underlying reader.
    /// Returns `EOF` (-1) at end of stream, or error.
    #[inline]
    fn next_raw(&mut self) -> io::Result<i32> {
        if !self.peeked.is_empty() {
            // SAFETY: we just checked it's non-empty
            return Ok(unsafe { self.peeked.pop_front().unwrap_unchecked() } as i32);
        }
        let raw = self.read_char_from_buf()?;
        // If we are in marked mode, record this char for replay on reset().
        if raw != EOF {
            if let Some(ref mut replay) = self.mark_replay {
                replay.push(unsafe { char::from_u32_unchecked(raw as u32) });
            }
        }
        Ok(raw)
    }

    /// Read one byte from the underlying BufReader using fill_buf/consume for efficiency.
    #[inline]
    fn read_byte(&mut self) -> io::Result<Option<u8>> {
        let b = {
            let buf = self.inner.fill_buf()?;
            if buf.is_empty() { return Ok(None); }
            buf[0]
        };
        self.inner.consume(1);
        Ok(Some(b))
    }

    /// Read one decoded char from the underlying BufReader.
    fn read_char_from_buf(&mut self) -> io::Result<i32> {
        // Read UTF-8 char manually: read bytes until a valid scalar.
        let b0 = match self.read_byte()? {
            None => return Ok(EOF),
            Some(b) => b,
        };
        let (n_more, mut codepoint) = if b0 & 0x80 == 0 {
            (0, b0 as u32)
        } else if b0 & 0xE0 == 0xC0 {
            (1, (b0 & 0x1F) as u32)
        } else if b0 & 0xF0 == 0xE0 {
            (2, (b0 & 0x0F) as u32)
        } else if b0 & 0xF8 == 0xF0 {
            (3, (b0 & 0x07) as u32)
        } else {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid UTF-8"));
        };
        for _ in 0..n_more {
            match self.read_byte()? {
                None => {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "incomplete UTF-8"))
                }
                Some(b) => {
                    codepoint = (codepoint << 6) | (b & 0x3F) as u32;
                }
            }
        }
        match char::from_u32(codepoint) {
            Some(c) => Ok(c as i32),
            None => Err(io::Error::new(io::ErrorKind::InvalidData, "invalid Unicode scalar")),
        }
    }

    // ── Public API ──────────────────────────────────────────────────────────

    /// Reads the next character, updating `last_char`, `position`, and `line_number`.
    /// Returns `EOF` at end-of-stream.
    ///
    /// Line counting mirrors Java read():
    ///   current==CR  -> increment
    ///   current==LF && lastChar!=CR  -> increment
    ///   current==EOF && lastChar not already CR/LF/EOF  -> increment (unterminated final line)
    ///
    /// Note: unlike the prior implementation, we do NOT add `&& lastChar != UNDEFINED`
    /// to the EOF guard — matching Java where UNDEFINED is not CR/LF/EOF so empty file = 1 line.
    #[inline]
    pub fn read(&mut self) -> io::Result<i32> {
        let current = self.next_raw()?;
        if current == CR as i32
            || (current == LF as i32 && self.last_char != CR as i32)
            || (current == EOF
                && self.last_char != CR as i32
                && self.last_char != LF as i32
                && self.last_char != EOF)
        {
            self.line_number += 1;
        }
        // Byte tracking (mirrors Java: if encoder != null && current != EOF).
        if let Some(enc) = self.encoder {
            if current != EOF {
                self.bytes_read += enc.encoded_len(current as u32) as u64;
            }
        }
        self.last_char = current;
        self.position += 1;
        Ok(current)
    }

    /// Reads up to `buf.len()` characters into `buf`, updating tracking state.
    /// Returns number of chars read, or 0 at EOF.
    pub fn read_buf(&mut self, buf: &mut [char]) -> io::Result<usize> {
        let length = buf.len();
        if length == 0 {
            return Ok(0);
        }
        let mut count = 0usize;
        for i in 0..length {
            let raw = self.next_raw()?;
            if raw == EOF {
                if count == 0 {
                    // Mirrors Java: len==EOF -> lastChar=EOF, no position change
                    self.last_char = EOF;
                    return Ok(0);
                }
                break;
            }
            buf[i] = char::from_u32(raw as u32).unwrap();
            count += 1;
        }
        // Line counting for buffer read (mirrors Java read(char[],int,int)):
        for i in 0..count {
            let ch = buf[i];
            if ch == LF {
                let prev = if i > 0 { buf[i - 1] as i32 } else { self.last_char };
                if prev != CR as i32 {
                    self.line_number += 1;
                }
            } else if ch == CR {
                self.line_number += 1;
            }
        }
        // Byte tracking for buffer read.
        if let Some(enc) = self.encoder {
            for i in 0..count {
                self.bytes_read += enc.encoded_len(buf[i] as u32) as u64;
            }
        }
        self.last_char = buf[count - 1] as i32;
        self.position += count as u64;
        Ok(count)
    }

    /// Peeks at the next character WITHOUT advancing `last_char` or `position`.
    /// Returns `EOF` at end-of-stream.
    pub fn peek(&mut self) -> io::Result<i32> {
        if let Some(&ch) = self.peeked.front() {
            return Ok(ch as i32);
        }
        let raw = self.read_char_from_buf()?;
        if raw != EOF {
            self.peeked.push_back(char::from_u32(raw as u32).unwrap());
        }
        Ok(raw)
    }

    /// Peeks up to `buf.len()` characters without advancing `last_char`/`position`.
    /// Returns the number of chars actually peeked.
    pub fn peek_buf(&mut self, buf: &mut [char]) -> io::Result<usize> {
        let n = buf.len();
        // Reserve capacity upfront to avoid repeated reallocations.
        // (VecDeque doesn't have reserve_exact but reserve works fine.)
        if self.peeked.len() < n {
            self.peeked.reserve(n - self.peeked.len());
        }
        // Fill peeked buffer if needed.
        while self.peeked.len() < n {
            let raw = self.read_char_from_buf()?;
            if raw == EOF {
                break;
            }
            self.peeked.push_back(char::from_u32(raw as u32).unwrap());
        }
        let count = self.peeked.len().min(n);
        // Copy from the deque into buf (deque may not be contiguous).
        for (i, &ch) in self.peeked.iter().take(count).enumerate() {
            buf[i] = ch;
        }
        Ok(count)
    }

    /// Returns the last character returned by `read()`.
    /// `UNDEFINED` if no character has been read; `EOF` after close/EOF.
    pub fn last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number (1-based, +1 mid-line).
    ///
    /// Mirrors Java `getLineNumber()`:
    /// - If `last_char` is CR/LF/UNDEFINED/EOF the counter is exact.
    /// - Otherwise returns `line_number + 1` (mid-line adjustment).
    pub fn line_number(&self) -> u64 {
        if self.last_char == CR as i32
            || self.last_char == LF as i32
            || self.last_char == UNDEFINED
            || self.last_char == EOF
        {
            self.line_number
        } else {
            self.line_number + 1
        }
    }

    /// Returns the number of characters read so far.
    pub fn position(&self) -> u64 {
        self.position
    }

    /// Returns the number of bytes read.
    /// Only meaningful when byte tracking is configured via `new_with_charset`.
    pub fn bytes_read(&self) -> u64 {
        self.bytes_read
    }

    /// Saves the current tracking state as a mark.
    /// All chars read from the underlying stream after this point are recorded
    /// so that reset() can replay them.
    pub fn mark(&mut self) {
        self.line_number_mark = self.line_number;
        self.last_char_mark = self.last_char;
        self.position_mark = self.position;
        self.bytes_read_mark = self.bytes_read;
        // Save the current peeked buffer; on reset it goes back to the front.
        self.mark_peeked = self.peeked.iter().copied().collect();
        // Start a fresh replay buffer. Any chars already in `peeked` will be
        // consumed by callers BEFORE new chars from the stream, so they don't
        // need to go into mark_replay — they're already saved in mark_peeked.
        self.mark_replay = Some(Vec::new());
    }

    /// Resets to the last mark. No-op if mark was never called.
    pub fn reset(&mut self) {
        self.line_number = self.line_number_mark;
        self.last_char = self.last_char_mark;
        self.position = self.position_mark;
        self.bytes_read = self.bytes_read_mark;
        // Reconstruct peeked: saved peeked chars + any chars read from stream
        // since the mark.
        let mut restored: VecDeque<char> = self.mark_peeked.iter().copied().collect();
        if let Some(ref replay) = self.mark_replay {
            restored.extend(replay.iter().copied());
        }
        self.peeked = restored;
        // Keep mark_replay active (reset can be called multiple times).
        self.mark_replay = Some(Vec::new());
        self.mark_peeked = self.peeked.iter().copied().collect();
    }

    /// Bulk-reads ASCII bytes into `out` until one of the bytes in `stop_bytes` is encountered
    /// (or EOF). The stopping byte is NOT consumed and NOT appended to `out`.
    /// Only works when peeked buffer is empty (returns immediately otherwise).
    /// Updates position counter. Does NOT update line_number (caller must handle that).
    /// Returns the stopping byte as i32, or EOF (-1).
    pub fn read_ascii_bulk(&mut self, out: &mut String, stop_bytes: &[u8]) -> io::Result<()> {
        // Only fast-path when there's nothing peeked
        if !self.peeked.is_empty() {
            return Ok(());
        }
        loop {
            // Determine how many bytes we can consume without hitting a stop or non-ASCII
            let (end, buf_len) = {
                let buf = self.inner.fill_buf()?;
                if buf.is_empty() {
                    break;
                }
                let mut end = buf.len();
                for (i, &b) in buf.iter().enumerate() {
                    if b >= 128 || stop_bytes.contains(&b) {
                        end = i;
                        break;
                    }
                }
                (end, buf.len())
            };
            if end == 0 {
                break; // stop byte is first
            }
            // Re-acquire buffer to copy data (short-lived borrow)
            {
                let buf = self.inner.fill_buf()?;
                // SAFETY: all bytes [0..end] are ASCII (< 128), so valid UTF-8
                let chunk = unsafe { std::str::from_utf8_unchecked(&buf[..end]) };
                out.push_str(chunk);
                self.position += end as u64;
                // Track mark replay if active
                if self.mark_replay.is_some() {
                    let chars: Vec<char> = buf[..end].iter().map(|&b| b as char).collect();
                    if let Some(ref mut replay) = self.mark_replay {
                        replay.extend(chars);
                    }
                }
            }
            self.inner.consume(end);
            if end < buf_len {
                break; // hit a stop byte or non-ASCII
            }
        }
        Ok(())
    }

    /// Reads and returns the current line **without** the line terminator.
    ///
    /// On CR, peeks ahead and consumes a following LF (CRLF counts once).
    /// Returns `None` at EOF.
    ///
    /// Only intended for use when processing comments (mirrors Java's comment).
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        if self.peek()? == EOF {
            return Ok(None);
        }
        let mut buf = String::new();
        loop {
            let current = self.read()?;
            if current == CR as i32 {
                // Consume following LF if present (CRLF)
                if self.peek()? == LF as i32 {
                    self.read()?;
                }
                break;
            }
            if current == EOF || current == LF as i32 {
                break;
            }
            buf.push(char::from_u32(current as u32).unwrap());
        }
        Ok(Some(buf))
    }

    /// Closes the underlying reader and sets `last_char` to EOF.
    pub fn close(mut self) -> io::Result<()> {
        self.last_char = EOF;
        // BufReader dropped here
        Ok(())
    }
}

// ── Unit tests ──────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn reader(s: &str) -> ExtendedBufferedReader<Cursor<Vec<u8>>> {
        ExtendedBufferedReader::new(Cursor::new(s.as_bytes().to_vec()))
    }

    #[test]
    fn test_empty() {
        let mut r = reader("");
        assert_eq!(r.last_char(), UNDEFINED);
        assert_eq!(r.line_number(), 0); // UNDEFINED -> exact, lineNumber=0
        assert_eq!(r.peek().unwrap(), EOF);
        assert_eq!(r.read().unwrap(), EOF);
        assert_eq!(r.last_char(), EOF);
        // Java: empty file => EOF read increments lineNumber to 1 (UNDEFINED is not CR/LF/EOF)
        assert_eq!(r.line_number(), 1);
    }

    #[test]
    fn test_single_lf() {
        let mut r = reader("\n");
        assert_eq!(r.line_number(), 0); // UNDEFINED -> mid-line? No, UNDEFINED returns exact
        let ch = r.read().unwrap();
        assert_eq!(ch, LF as i32);
        assert_eq!(r.line_number(), 1);
        assert_eq!(r.position(), 1);
    }

    #[test]
    fn test_single_cr() {
        let mut r = reader("\r");
        let ch = r.read().unwrap();
        assert_eq!(ch, CR as i32);
        assert_eq!(r.line_number(), 1);
    }

    #[test]
    fn test_crlf_counts_once() {
        let mut r = reader("\r\n");
        r.read().unwrap(); // CR
        assert_eq!(r.line_number(), 1);
        r.read().unwrap(); // LF (after CR -> no extra count)
        assert_eq!(r.line_number(), 1);
    }

    #[test]
    fn test_unterminated_final_line() {
        // "abc" — no newline at end; EOF should count as line end
        let mut r = reader("abc");
        r.read().unwrap(); // a
        r.read().unwrap(); // b
        r.read().unwrap(); // c
        assert_eq!(r.line_number(), 1); // mid-line +1
        r.read().unwrap(); // EOF -> triggers line count
        assert_eq!(r.line_number(), 1); // lastChar==EOF -> exact
    }

    #[test]
    fn test_mid_line_plus_one() {
        let mut r = reader("ab\ncd");
        r.read().unwrap(); // a
        assert_eq!(r.line_number(), 1); // mid line 1
        r.read().unwrap(); // b
        assert_eq!(r.line_number(), 1);
        r.read().unwrap(); // LF
        assert_eq!(r.line_number(), 1); // lastChar==LF -> exact
        r.read().unwrap(); // c
        assert_eq!(r.line_number(), 2); // mid line 2
    }

    #[test]
    fn test_position_tracking() {
        let mut r = reader("hello");
        for i in 1..=5 {
            r.read().unwrap();
            assert_eq!(r.position(), i);
        }
    }

    #[test]
    fn test_peek_does_not_advance() {
        let mut r = reader("ab");
        let p = r.peek().unwrap();
        assert_eq!(p, 'a' as i32);
        assert_eq!(r.last_char(), UNDEFINED);
        assert_eq!(r.position(), 0);
        let c = r.read().unwrap();
        assert_eq!(c, 'a' as i32);
        assert_eq!(r.position(), 1);
    }

    #[test]
    fn test_read_line_crlf() {
        let mut r = reader("line1\r\nline2");
        let l = r.read_line().unwrap();
        assert_eq!(l, Some("line1".to_string()));
        let l2 = r.read_line().unwrap();
        assert_eq!(l2, Some("line2".to_string()));
        let l3 = r.read_line().unwrap();
        assert_eq!(l3, None);
    }

    #[test]
    fn test_read_line_lone_cr() {
        let mut r = reader("a\rb");
        let l = r.read_line().unwrap();
        assert_eq!(l, Some("a".to_string()));
    }

    #[test]
    fn test_mark_reset() {
        let mut r = reader("abcd");
        r.read().unwrap(); // a
        r.read().unwrap(); // b
        r.mark();
        let pos = r.position();
        let ln = r.line_number();
        r.read().unwrap(); // c
        r.read().unwrap(); // d
        r.reset();
        assert_eq!(r.position(), pos);
        assert_eq!(r.line_number(), ln);
        let c = r.read().unwrap();
        assert_eq!(c, 'c' as i32);
    }

    #[test]
    fn test_multiple_newlines() {
        let mut r = reader("a\nb\nc");
        r.read().unwrap(); // a
        r.read().unwrap(); // \n  -> line 1
        r.read().unwrap(); // b
        assert_eq!(r.line_number(), 2); // mid line 2
        r.read().unwrap(); // \n -> line 2
        r.read().unwrap(); // c
        assert_eq!(r.line_number(), 3); // mid line 3
        r.read().unwrap(); // EOF -> line 3
        assert_eq!(r.line_number(), 3); // lastChar==EOF -> exact
    }

    #[test]
    fn test_byte_tracking_utf8() {
        // UTF-8: ASCII chars are 1 byte each.
        let mut r = ExtendedBufferedReader::new_with_charset(
            Cursor::new("abc".as_bytes().to_vec()),
            Some(Charset::Utf8),
            true,
        );
        assert_eq!(r.bytes_read(), 0);
        r.read().unwrap(); // 'a' -> 1 byte
        assert_eq!(r.bytes_read(), 1);
        r.read().unwrap(); // 'b' -> 1 byte
        assert_eq!(r.bytes_read(), 2);
        r.read().unwrap(); // 'c' -> 1 byte
        assert_eq!(r.bytes_read(), 3);
    }

    #[test]
    fn test_byte_tracking_utf16be() {
        // UTF-16BE: each ASCII char takes 2 bytes.
        let mut r = ExtendedBufferedReader::new_with_charset(
            Cursor::new("ab".as_bytes().to_vec()),
            Some(Charset::Utf16Be),
            true,
        );
        r.read().unwrap(); // 'a' -> 2 bytes
        assert_eq!(r.bytes_read(), 2);
        r.read().unwrap(); // 'b' -> 2 bytes
        assert_eq!(r.bytes_read(), 4);
    }

    #[test]
    fn test_byte_tracking_disabled() {
        // Without track_bytes, bytes_read stays 0.
        let mut r = ExtendedBufferedReader::new_with_charset(
            Cursor::new("abc".as_bytes().to_vec()),
            Some(Charset::Utf8),
            false,
        );
        r.read().unwrap();
        r.read().unwrap();
        assert_eq!(r.bytes_read(), 0);
    }

    #[test]
    fn test_byte_tracking_mark_reset() {
        // Mark/reset should restore bytes_read.
        let mut r = ExtendedBufferedReader::new_with_charset(
            Cursor::new("abcd".as_bytes().to_vec()),
            Some(Charset::Utf8),
            true,
        );
        r.read().unwrap(); // 'a'
        r.read().unwrap(); // 'b'
        assert_eq!(r.bytes_read(), 2);
        r.mark();
        r.read().unwrap(); // 'c'
        r.read().unwrap(); // 'd'
        assert_eq!(r.bytes_read(), 4);
        r.reset();
        assert_eq!(r.bytes_read(), 2);
    }

    #[test]
    fn test_peek_buf() {
        let mut r = reader("abcde");
        let mut buf = ['\0'; 3];
        let n = r.peek_buf(&mut buf).unwrap();
        assert_eq!(n, 3);
        assert_eq!(&buf[..3], &['a', 'b', 'c']);
        // Peek doesn't advance position.
        assert_eq!(r.position(), 0);
        assert_eq!(r.last_char(), UNDEFINED);
        // Now read one char — should get 'a'.
        let c = r.read().unwrap();
        assert_eq!(c, 'a' as i32);
    }
}
