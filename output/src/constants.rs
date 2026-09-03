/// Backslash character.
pub const BACKSLASH: char = '\\';

/// Backspace character.
pub const BACKSPACE: char = '\x08';

/// Comma character (default delimiter).
pub const COMMA: char = ',';

/// Comment start character.
pub const COMMENT: char = '#';

/// Carriage return.
pub const CR: char = '\r';

/// RFC 4180 line separator (CRLF).
pub const CRLF: &str = "\r\n";

/// Double-quote character.
pub const DOUBLE_QUOTE_CHAR: char = '"';

/// Empty string.
pub const EMPTY: &str = "";

/// End of stream sentinel (EOF).
pub const END_OF_STREAM: i32 = -1;

/// Form feed.
pub const FF: char = '\x0C';

/// Line feed.
pub const LF: char = '\n';

/// Unicode line separator.
pub const LINE_SEPARATOR: &str = "\u{2028}";

/// Unicode next line.
pub const NEXT_LINE: &str = "\u{0085}";

/// Unicode paragraph separator.
pub const PARAGRAPH_SEPARATOR: &str = "\u{2029}";

/// Pipe character.
pub const PIPE: char = '|';

/// ASCII record separator (0x1E = 30).
pub const RS: char = '\x1E';

/// Space character.
pub const SP: char = ' ';

/// Tab character.
pub const TAB: char = '\t';

/// Undefined lookahead sentinel (uninitialized state).
pub const UNDEFINED: i32 = -2;

/// ASCII unit separator (0x1F = 31).
pub const US: char = '\x1F';

/// Disabled sentinel for optional single-character fields (0xFFFE = '&#xFFFE;').
/// Used when a CSVFormat field (quote, escape, commentMarker) is None.
pub const DISABLED: i32 = 0xFFFE;

/// Replicates Java Character.isWhitespace(int) exactly.
/// Used for ignoreSurroundingSpaces and trim logic.
#[inline]
pub fn is_java_whitespace(c: i32) -> bool {
    matches!(c, 0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0x1C | 0x1D | 0x1E | 0x1F | 0x20)
}
