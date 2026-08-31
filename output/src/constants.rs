//! Private constants ported from Java `Constants`.

pub const BACKSLASH: char = '\\';
pub const BACKSPACE: char = '\x08';
pub const COMMA: &str = ",";
pub const COMMENT: char = '#';
pub const CR: char = '\r';
pub const CRLF: &str = "\r\n";
pub const DOUBLE_QUOTE_CHAR: char = '"';
pub const EMPTY: &str = "";
pub const FF: char = '\x0C';
pub const LF: char = '\n';
/// Unicode line separator U+2028
pub const LINE_SEPARATOR: &str = "\u{2028}";
/// Unicode next line U+0085
pub const NEXT_LINE: &str = "\u{0085}";
/// Unicode paragraph separator U+2029
pub const PARAGRAPH_SEPARATOR: &str = "\u{2029}";
pub const PIPE: char = '|';
/// ASCII record separator (decimal 30)
pub const RS: char = '\x1E';
pub const SP: char = ' ';
pub const SQL_NULL_STRING: &str = "\\N";
pub const TAB: char = '\t';
/// ASCII unit separator (decimal 31)
pub const US: char = '\x1F';

/// Sentinel: undefined lookahead (Java UNDEFINED = -2)
pub const UNDEFINED: i32 = -2;
/// Sentinel: end of file (Java EOF = -1)
pub const EOF_SENTINEL: i32 = -1;
