//! Internal constants mirroring org.apache.commons.csv.Constants

pub const BACKSLASH: char = '\\';
pub const BACKSPACE: char = '\x08';
pub const COMMA: char = ',';
/// Starts a comment; the remainder of the line is the comment.
pub const COMMENT: char = '#';
pub const CR: char = '\r';
/// RFC 4180 defines line breaks as CRLF
pub const CRLF: &str = "\r\n";
pub const DOUBLE_QUOTE: char = '"';
pub const EMPTY: &str = "";
/// The end of stream symbol
pub const END_OF_STREAM: i32 = -1;
pub const FF: char = '\x0C';
pub const LF: char = '\n';
/// Unicode line separator U+2028
pub const LINE_SEPARATOR: &str = "\u{2028}";
/// Unicode next line U+0085
pub const NEXT_LINE: &str = "\u{0085}";
/// Unicode paragraph separator U+2029
pub const PARAGRAPH_SEPARATOR: &str = "\u{2029}";
pub const PIPE: char = '|';
/// ASCII record separator
pub const RS: char = '\x1E'; // 30
pub const SP: char = ' ';
pub const TAB: char = '\t';
/// Undefined state for the lookahead char
pub const UNDEFINED: i32 = -2;
/// ASCII unit separator
pub const US: char = '\x1F'; // 31

/// Lexer disabled sentinel: U+FFFE (not a valid Unicode scalar but used as sentinel u16/char)
pub const DISABLED: char = '\u{FFFE}';
