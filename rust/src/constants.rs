pub(crate) const BACKSLASH: char = '\\';
pub(crate) const BACKSPACE: char = '\x08';
pub(crate) const COMMA: &str = ",";
pub(crate) const COMMENT: char = '#';
pub(crate) const CR: char = '\r';
pub(crate) const CRLF: &str = "\r\n";
pub(crate) const DOUBLE_QUOTE_CHAR: char = '"';
pub(crate) const EMPTY: &str = "";
pub(crate) const EMPTY_STRING_ARRAY: &[&str] = &[];
pub(crate) const FF: char = '\x0C';
pub(crate) const LF: char = '\n';
pub(crate) const LINE_SEPARATOR: &str = "\u{2028}";
pub(crate) const NEXT_LINE: &str = "\u{0085}";
pub(crate) const PARAGRAPH_SEPARATOR: &str = "\u{2029}";
pub(crate) const PIPE: char = '|';
pub(crate) const RS: char = '\x1E';
pub(crate) const SP: char = ' ';
pub(crate) const SQL_NULL_STRING: &str = "\\N";
pub(crate) const TAB: char = '\t';
pub(crate) const UNDEFINED: i32 = -2;
pub(crate) const US: char = '\x1F';

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backslash() {
        assert_eq!(BACKSLASH, '\\');
        assert_eq!(BACKSLASH as u32, 0x5C);
    }

    #[test]
    fn test_backspace() {
        assert_eq!(BACKSPACE as u32, 0x08);
    }

    #[test]
    fn test_comma() {
        assert_eq!(COMMA, ",");
        assert_eq!(COMMA.len(), 1);
    }

    #[test]
    fn test_comment() {
        assert_eq!(COMMENT, '#');
    }

    #[test]
    fn test_cr() {
        assert_eq!(CR, '\r');
        assert_eq!(CR as u32, 0x0D);
    }

    #[test]
    fn test_crlf() {
        assert_eq!(CRLF, "\r\n");
        assert_eq!(CRLF.len(), 2);
    }

    #[test]
    fn test_double_quote_char() {
        assert_eq!(DOUBLE_QUOTE_CHAR, '"');
        assert_eq!(DOUBLE_QUOTE_CHAR as u32, 0x22);
    }

    #[test]
    fn test_empty() {
        assert_eq!(EMPTY, "");
        assert!(EMPTY.is_empty());
    }

    #[test]
    fn test_empty_string_array() {
        assert_eq!(EMPTY_STRING_ARRAY.len(), 0);
        assert!(EMPTY_STRING_ARRAY.is_empty());
    }

    #[test]
    fn test_ff() {
        assert_eq!(FF as u32, 0x0C);
    }

    #[test]
    fn test_lf() {
        assert_eq!(LF, '\n');
        assert_eq!(LF as u32, 0x0A);
    }

    #[test]
    fn test_line_separator() {
        // Unicode line separator U+2028
        let ch: char = LINE_SEPARATOR.chars().next().unwrap();
        assert_eq!(ch as u32, 0x2028);
    }

    #[test]
    fn test_next_line() {
        // Unicode next line U+0085
        let ch: char = NEXT_LINE.chars().next().unwrap();
        assert_eq!(ch as u32, 0x0085);
    }

    #[test]
    fn test_paragraph_separator() {
        // Unicode paragraph separator U+2029
        let ch: char = PARAGRAPH_SEPARATOR.chars().next().unwrap();
        assert_eq!(ch as u32, 0x2029);
    }

    #[test]
    fn test_pipe() {
        assert_eq!(PIPE, '|');
    }

    #[test]
    fn test_rs() {
        // ASCII record separator = 30 (0x1E)
        assert_eq!(RS as u32, 30);
    }

    #[test]
    fn test_sp() {
        assert_eq!(SP, ' ');
        assert_eq!(SP as u32, 0x20);
    }

    #[test]
    fn test_sql_null_string() {
        assert_eq!(SQL_NULL_STRING, "\\N");
        assert_eq!(SQL_NULL_STRING.len(), 2);
    }

    #[test]
    fn test_tab() {
        assert_eq!(TAB, '\t');
        assert_eq!(TAB as u32, 0x09);
    }

    #[test]
    fn test_undefined() {
        assert_eq!(UNDEFINED, -2);
    }

    #[test]
    fn test_us() {
        // ASCII unit separator = 31 (0x1F)
        assert_eq!(US as u32, 31);
    }
}
