use crate::constants::{CR, END_OF_STREAM, LF, UNDEFINED};
use encoding_rs::{Decoder, DecoderResult, Encoding, UTF_8};
use std::collections::VecDeque;
use std::io;

/// Convert a UTF-16 unit (or surrogate pair) to a Unicode codepoint (as i32).
#[inline]
fn utf16_pair_to_codepoint(hi: u16, lo: u16) -> i32 {
    if hi >= 0xD800 && hi <= 0xDBFF && lo >= 0xDC00 && lo <= 0xDFFF {
        // Surrogate pair → supplementary code point
        let cp = 0x10000u32 + ((hi as u32 - 0xD800) << 10) + (lo as u32 - 0xDC00);
        cp as i32
    } else {
        hi as i32
    }
}

/// Extended buffered reader that tracks character and line positions.
/// Mirrors Java's ExtendedBufferedReader (crate-internal).
///
/// Wraps any `io::Read` byte source, decodes characters using the specified
/// charset (defaulting to UTF-8), and provides:
/// - single-char / multi-char lookahead without consuming
/// - last-char tracking
/// - 0-based line counter (incremented at each CR, LF, or standalone CR)
/// - absolute character-position counter
/// - byte-position counter matching the source encoding (via encoding_rs)
pub(crate) struct ExtendedBufferedReader<R: io::Read> {
    inner: R,
    /// Raw byte buffer
    buf: Vec<u8>,
    pos: usize,
    filled: usize,
    /// encoding_rs decoder for the source charset
    decoder: Decoder,
    /// Decoded chars waiting to be consumed (with their byte costs)
    peek_queue: VecDeque<(i32, usize)>,
    pub(crate) last_char: i32,
    /// Number of EOL sequences seen so far (0-based, incremented after CR/LF)
    pub(crate) line_number: u64,
    /// Number of characters returned by read() so far
    pub(crate) position: u64,
    /// Number of bytes read in the SOURCE encoding
    pub(crate) bytes_read: u64,
    closed: bool,
    /// Set when the underlying reader returned 0 bytes (EOF signal to decoder)
    input_exhausted: bool,
    /// Set after we've called the decoder with last=true (it rejects further calls)
    decoder_finished: bool,
}

const BUF_SIZE: usize = 8192;

impl<R: io::Read> ExtendedBufferedReader<R> {
    /// Creates a new ExtendedBufferedReader wrapping the given reader using UTF-8.
    pub(crate) fn new(reader: R) -> Self {
        Self::with_charset(reader, UTF_8)
    }

    /// Creates a new ExtendedBufferedReader with an explicit charset.
    /// Use this when the source byte stream is not UTF-8 (e.g., ISO-8859-1).
    pub(crate) fn with_charset(reader: R, encoding: &'static Encoding) -> Self {
        ExtendedBufferedReader {
            inner: reader,
            buf: vec![0u8; BUF_SIZE],
            pos: 0,
            filled: 0,
            decoder: encoding.new_decoder_without_bom_handling(),
            peek_queue: VecDeque::new(),
            last_char: UNDEFINED,
            line_number: 0,
            position: 0,
            bytes_read: 0,
            closed: false,
            input_exhausted: false,
            decoder_finished: false,
        }
    }

    /// Returns whether this reader has been closed.
    pub(crate) fn is_closed(&self) -> bool {
        self.closed
    }

    /// Close the reader (sets last_char to EOF).
    pub(crate) fn close(&mut self) {
        self.last_char = END_OF_STREAM;
        self.closed = true;
    }

    /// Returns the number of bytes read so far in the source encoding.
    pub(crate) fn get_bytes_read(&self) -> u64 {
        self.bytes_read
    }

    // -----------------------------------------------------------------------
    // Low-level byte buffering & charset decoding
    // -----------------------------------------------------------------------

    /// Refill byte buffer from inner reader. Returns true if bytes available.
    fn fill_buf(&mut self) -> io::Result<bool> {
        if self.pos < self.filled {
            return Ok(true);
        }
        if self.input_exhausted {
            return Ok(false);
        }
        let n = self.inner.read(&mut self.buf)?;
        if n == 0 {
            self.input_exhausted = true;
            return Ok(false);
        }
        self.pos = 0;
        self.filled = n;
        Ok(true)
    }

    /// Decode one Unicode code point from the byte buffer using the configured charset.
    /// Returns (END_OF_STREAM, 0) at EOF.
    /// The second element of the tuple is the number of source bytes consumed.
    ///
    /// We feed the stateful decoder ONE BYTE AT A TIME so that we never over-consume;
    /// for multi-byte charsets the decoder accumulates state between calls until it
    /// emits a code point.
    fn decode_one_char(&mut self) -> io::Result<(i32, usize)> {
        // 2 UTF-16 units: enough for BMP (1 unit) or a surrogate pair (2 units).
        let mut out = [0u16; 2];
        let mut total_bytes: usize = 0;

        loop {
            // Try to get one more byte.
            let have_input = self.fill_buf()?;

            if !have_input {
                if self.decoder_finished {
                    return Ok((END_OF_STREAM, 0));
                }
                // No more input — flush the decoder so it can emit any pending state.
                self.decoder_finished = true;
                let (_result, _consumed, written) =
                    self.decoder.decode_to_utf16_without_replacement(b"", &mut out, true);
                if written == 0 {
                    return Ok((END_OF_STREAM, 0));
                }
                // Emit the flushed code point.
                return Ok((utf16_pair_to_codepoint(out[0], if written >= 2 { out[1] } else { 0 }), total_bytes));
            }

            let byte = self.buf[self.pos];

            // Fast path: ASCII bytes (0x00–0x7F) are the same in every charset —
            // skip the encoding_rs round-trip entirely.
            if byte < 0x80 && total_bytes == 0 {
                self.pos += 1;
                return Ok((byte as i32, 1));
            }

            // Feed exactly one byte to the decoder.
            let byte_slice = [byte];
            let (result, _consumed, written) =
                self.decoder.decode_to_utf16_without_replacement(&byte_slice, &mut out, false);

            match result {
                DecoderResult::InputEmpty => {
                    // The decoder consumed this byte but hasn't finished a code point yet
                    // (multi-byte sequence in progress).  Advance past it and loop.
                    self.pos += 1;
                    total_bytes += 1;
                    // written might still be 0 here (accumulating multi-byte).
                    // If written > 0 the decoder emitted a char alongside consuming this byte.
                    if written > 0 {
                        return Ok((utf16_pair_to_codepoint(out[0], if written >= 2 { out[1] } else { 0 }), total_bytes));
                    }
                    // Need more bytes → loop.
                }
                DecoderResult::OutputFull => {
                    // Decoder filled our output buffer — exactly one code point (possibly 2 surrogates).
                    self.pos += 1;
                    total_bytes += 1;
                    return Ok((utf16_pair_to_codepoint(out[0], if written >= 2 { out[1] } else { 0 }), total_bytes));
                }
                DecoderResult::Malformed(bad_bytes, _) => {
                    // Malformed sequence: skip the bad byte(s) and return U+FFFD.
                    let consumed = bad_bytes as usize;
                    self.pos += consumed;
                    total_bytes += consumed;
                    return Ok((0xFFFD, total_bytes));
                }
            }
        }
    }

    /// Ensure `peek_queue` has at least `n` entries, decoding as needed.
    fn ensure_peek(&mut self, n: usize) -> io::Result<()> {
        while self.peek_queue.len() < n {
            let (ch, cost) = self.decode_one_char()?;
            self.peek_queue.push_back((ch, cost));
            if ch == END_OF_STREAM {
                break;
            }
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Public API
    // -----------------------------------------------------------------------

    /// Reads the next character, returning END_OF_STREAM (-1) on EOF.
    /// Updates last_char, line_number, position, bytes_read.
    pub(crate) fn read(&mut self) -> io::Result<i32> {
        let (current, byte_cost) = if let Some(entry) = self.peek_queue.pop_front() {
            entry
        } else {
            self.decode_one_char()?
        };

        // Accumulate byte cost (zero for END_OF_STREAM)
        self.bytes_read += byte_cost as u64;

        // Line counting: mirrors Java exactly
        // Increment lineNumber on: CR, LF (when prev != CR), EOF (when prev wasn't EOL/EOF/UNDEFINED)
        if current == CR as i32
            || (current == LF as i32 && self.last_char != CR as i32)
            || (current == END_OF_STREAM
                && self.last_char != CR as i32
                && self.last_char != LF as i32
                && self.last_char != END_OF_STREAM)
        {
            self.line_number += 1;
        }

        self.last_char = current;
        self.position += 1;
        Ok(current)
    }

    /// Returns the last character read without advancing.
    pub(crate) fn get_last_char(&self) -> i32 {
        self.last_char
    }

    /// Returns the current line number.
    /// Mirrors Java: if lastChar is CR/LF/UNDEFINED/EOF returns lineNumber directly,
    /// otherwise returns lineNumber+1 (to account for the in-progress line).
    pub(crate) fn get_current_line_number(&self) -> u64 {
        if self.last_char == CR as i32
            || self.last_char == LF as i32
            || self.last_char == UNDEFINED
            || self.last_char == END_OF_STREAM
        {
            self.line_number
        } else {
            self.line_number + 1
        }
    }

    /// Returns the current character position (absolute offset, chars read).
    pub(crate) fn get_position(&self) -> u64 {
        self.position
    }

    /// Peeks at the next character without consuming it.
    /// Returns END_OF_STREAM at EOF.
    pub(crate) fn peek(&mut self) -> io::Result<i32> {
        self.ensure_peek(1)?;
        Ok(self.peek_queue.front().map(|&(ch, _)| ch).unwrap_or(END_OF_STREAM))
    }

    /// Looks ahead one character (alias for peek, mirrors Java lookAhead).
    pub(crate) fn look_ahead(&mut self) -> io::Result<i32> {
        self.peek()
    }

    /// Peeks at multiple characters into buf (fills with decoded chars, or END_OF_STREAM).
    /// Does not advance position/last_char.
    pub(crate) fn peek_chars(&mut self, buf: &mut [i32]) -> io::Result<()> {
        self.ensure_peek(buf.len())?;
        for (i, slot) in buf.iter_mut().enumerate() {
            *slot = self.peek_queue.get(i).map(|&(ch, _)| ch).unwrap_or(END_OF_STREAM);
        }
        Ok(())
    }

    /// Reads multiple characters into buf, returning the count read (or END_OF_STREAM=-1 on immediate EOF).
    pub(crate) fn read_chars(&mut self, buf: &mut [i32]) -> io::Result<i32> {
        if buf.is_empty() {
            return Ok(0);
        }
        let first = self.read()?;
        if first == END_OF_STREAM {
            return Ok(END_OF_STREAM);
        }
        buf[0] = first;
        let mut count = 1usize;
        while count < buf.len() {
            let c = self.read()?;
            if c == END_OF_STREAM {
                break;
            }
            buf[count] = c;
            count += 1;
        }
        Ok(count as i32)
    }

    /// Reads a line (terminated by LF/CRLF/CR), returning None on EOF.
    /// Mirrors Java readLine(): does NOT include the line terminator.
    pub(crate) fn read_line(&mut self) -> io::Result<Option<String>> {
        if self.peek()? == END_OF_STREAM {
            return Ok(None);
        }
        let mut buffer = String::new();
        loop {
            let current = self.read()?;
            if current == CR as i32 {
                // consume LF if next
                if self.peek()? == LF as i32 {
                    self.read()?;
                }
                break;
            }
            if current == END_OF_STREAM || current == LF as i32 {
                break;
            }
            buffer.push(char::from_u32(current as u32).unwrap_or('\u{FFFD}'));
        }
        Ok(Some(buffer))
    }
}
