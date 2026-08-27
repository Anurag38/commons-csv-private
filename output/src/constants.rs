/// Backslash character.
pub const BACKSLASH: char = '\\';

/// Backspace character.
pub const BACKSPACE: char = '\x08';

/// Comma string.
pub const COMMA: &str = ",";

/// Comment character — starts a comment; remainder of line is the comment.
pub const COMMENT: char = '#';

/// Carriage return.
pub const CR: char = '\r';

/// RFC 4180 defines line breaks as CRLF.
pub const CRLF: &str = "\r\n";

/// Double-quote character.
pub const DOUBLE_QUOTE_CHAR: char = '"';

/// Empty string.
pub const EMPTY: &str = "";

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

/// ASCII record separator (ASCII 30).
pub const RS: char = '\x1E';

/// Space character.
pub const SP: char = ' ';

/// SQL NULL string.
pub const SQL_NULL_STRING: &str = "\\N";

/// Tab character.
pub const TAB: char = '\t';

/// Undefined state for the lookahead char.
pub const UNDEFINED: i32 = -2;

/// ASCII unit separator (ASCII 31).
pub const US: char = '\x1F';
