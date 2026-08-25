/// Backslash character.
pub const BACKSLASH: char = '\\';

/// Backspace character.
pub const BACKSPACE: char = '\x08';

/// Comma string (default delimiter).
pub const COMMA: &str = ",";

/// Comment character: '#'.
pub const COMMENT: char = '#';

/// Carriage return character.
pub const CR: char = '\r';

/// CRLF string (RFC 4180 line break).
pub const CRLF: &str = "\r\n";

/// Double-quote character.
pub const DOUBLE_QUOTE_CHAR: char = '"';

/// Empty string constant.
pub const EMPTY: &str = "";

/// Form feed character.
pub const FF: char = '\x0C';

/// Line feed character.
pub const LF: char = '\n';

/// Unicode line separator.
pub const LINE_SEPARATOR: &str = "\u{2028}";

/// Unicode next line.
pub const NEXT_LINE: &str = "\u{0085}";

/// Unicode paragraph separator.
pub const PARAGRAPH_SEPARATOR: &str = "\u{2029}";

/// Pipe character.
pub const PIPE: char = '|';

/// ASCII record separator (decimal 30).
pub const RS: char = '\x1E';

/// Space character.
pub const SP: char = ' ';

/// SQL NULL string representation.
pub const SQL_NULL_STRING: &str = "\\N";

/// Tab character.
pub const TAB: char = '\t';

/// Undefined state sentinel for lookahead (maps to Java's -2).
pub const UNDEFINED: i32 = -2;

/// ASCII unit separator (decimal 31).
pub const US: char = '\x1F';
