// Shared constants (crate-internal) — ported from Java Constants.java
pub(crate) const BACKSLASH: char = '\\';
pub(crate) const BACKSPACE: char = '\x08';
pub(crate) const COMMA: char = ',';
pub(crate) const COMMENT: char = '#';
pub(crate) const CR: char = '\r';
pub(crate) const CRLF: &str = "\r\n";
pub(crate) const DOUBLE_QUOTE: char = '"';
pub(crate) const EMPTY: &str = "";
pub(crate) const FF: char = '\x0C';
pub(crate) const LF: char = '\n';
/// Unicode line separator U+2028.
pub(crate) const LINE_SEPARATOR: &str = "\u{2028}";
/// Unicode next line U+0085.
pub(crate) const NEXT_LINE: &str = "\u{0085}";
/// Unicode paragraph separator U+2029.
pub(crate) const PARAGRAPH_SEPARATOR: &str = "\u{2029}";
pub(crate) const PIPE: char = '|';
/// ASCII record separator (decimal 30).
pub(crate) const RS: char = '\x1E';
pub(crate) const SP: char = ' ';
pub(crate) const SQL_NULL_STRING: &str = "\\N";
pub(crate) const TAB: char = '\t';
/// Undefined state for the lookahead char.
pub(crate) const UNDEFINED: i32 = -2;
/// ASCII unit separator (decimal 31).
pub(crate) const US: char = '\x1F';
pub(crate) const END_OF_STREAM: i32 = -1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_character_values() {
        assert_eq!(BACKSLASH, '\\');
        assert_eq!(BACKSPACE, '\x08');
        assert_eq!(COMMA, ',');
        assert_eq!(COMMENT, '#');
        assert_eq!(CR, '\r');
        assert_eq!(LF, '\n');
        assert_eq!(DOUBLE_QUOTE, '"');
        assert_eq!(SP, ' ');
        assert_eq!(TAB, '\t');
        assert_eq!(PIPE, '|');
        assert_eq!(RS as u32, 30);
        assert_eq!(US as u32, 31);
    }

    #[test]
    fn test_string_values() {
        assert_eq!(CRLF, "\r\n");
        assert_eq!(EMPTY, "");
        assert_eq!(SQL_NULL_STRING, "\\N");
        assert_eq!(LINE_SEPARATOR, "\u{2028}");
        assert_eq!(NEXT_LINE, "\u{0085}");
        assert_eq!(PARAGRAPH_SEPARATOR, "\u{2029}");
    }

    #[test]
    fn test_sentinel_values() {
        assert_eq!(UNDEFINED, -2);
        assert_eq!(END_OF_STREAM, -1);
    }
}
