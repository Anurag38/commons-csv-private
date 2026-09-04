/// Constants for the commons-csv port.
///
/// Mirrors Java's `org.apache.commons.csv.Constants`.
/// Note: Java `char` is a UTF-16 code unit; Rust `char` is a Unicode scalar value (u32).
/// All constants here fit in ASCII/BMP so the mapping is 1:1.

pub const BACKSLASH: char = '\\';

pub const BACKSPACE: char = '\x08';

pub const COMMA: char = ',';

/// Starts a comment; the remainder of the line is the comment.
pub const COMMENT: char = '#';

pub const CR: char = '\r';

/// RFC 4180 defines line breaks as CRLF.
pub const CRLF: &str = "\r\n";

pub const DOUBLE_QUOTE_CHAR: char = '"';

pub const EMPTY: &str = "";

/// The end-of-stream sentinel value.
pub const END_OF_STREAM: i32 = -1;

pub const FF: char = '\x0C';

pub const LF: char = '\n';

/// Unicode line separator (U+2028).
pub const LINE_SEPARATOR: &str = "\u{2028}";

/// Unicode next line (U+0085).
pub const NEXT_LINE: &str = "\u{0085}";

/// Unicode paragraph separator (U+2029).
pub const PARAGRAPH_SEPARATOR: &str = "\u{2029}";

pub const PIPE: char = '|';

/// ASCII record separator (decimal 30).
pub const RS: char = '\x1E'; // 30

pub const SP: char = ' ';

pub const TAB: char = '\t';

/// Undefined state for the lookahead character.
pub const UNDEFINED: i32 = -2;

/// ASCII unit separator (decimal 31).
pub const US: char = '\x1F'; // 31
