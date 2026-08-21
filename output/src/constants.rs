/// Private constants for this crate (ported from Constants.java).

pub const BACKSLASH: char = '\\';
pub const BACKSPACE: char = '\x08';
pub const COMMA: &str = ",";
/// Starts a comment; the remainder of the line is the comment.
pub const COMMENT: char = '#';
pub const CR: char = '\r';
/// RFC 4180 defines line breaks as CRLF.
pub const CRLF: &str = "\r\n";
pub const DOUBLE_QUOTE_CHAR: char = '"';
pub const EMPTY: &str = "";
pub const FF: char = '\x0C';
pub const LF: char = '\n';
/// Unicode line separator.
pub const LINE_SEPARATOR: &str = "\u{2028}";
/// Unicode next line.
pub const NEXT_LINE: &str = "\u{0085}";
/// Unicode paragraph separator.
pub const PARAGRAPH_SEPARATOR: &str = "\u{2029}";
pub const PIPE: char = '|';
/// ASCII record separator (0x1E).
pub const RS: char = '\x1E';
pub const SP: char = ' ';
pub const SQL_NULL_STRING: &str = "\\N";
pub const TAB: char = '\t';
/// Undefined state for the lookahead char.
pub const UNDEFINED: i32 = -2;
/// ASCII unit separator (0x1F).
pub const US: char = '\x1F';
