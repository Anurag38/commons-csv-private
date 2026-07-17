use std::fmt;
use std::io;

/// Signals a CSV error. Mirrors the public contract of `CSVException` from Apache Commons CSV.
///
/// `Io` wraps underlying I/O failures; `Parse` carries a human-readable message describing
/// invalid CSV input (e.g., unterminated encapsulated token, unexpected token type).
#[derive(Debug)]
pub enum CsvError {
    /// An I/O error occurred while reading or writing CSV data.
    Io(io::Error),
    /// The CSV input is structurally invalid.
    Parse(String),
}

impl CsvError {
    /// Constructs a `Parse` variant using a format string, mirroring
    /// `CSVException(String format, Object... args)`.
    pub fn parse(msg: impl Into<String>) -> Self {
        CsvError::Parse(msg.into())
    }
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Io(e) => write!(f, "CSV I/O error: {}", e),
            CsvError::Parse(msg) => write!(f, "CSV parse error: {}", msg),
        }
    }
}

impl std::error::Error for CsvError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CsvError::Io(e) => Some(e),
            CsvError::Parse(_) => None,
        }
    }
}

impl From<io::Error> for CsvError {
    fn from(e: io::Error) -> Self {
        CsvError::Io(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;
    use std::io;

    #[test]
    fn parse_variant_display() {
        let err = CsvError::parse("(line 5) invalid parse sequence");
        assert_eq!(err.to_string(), "CSV parse error: (line 5) invalid parse sequence");
    }

    #[test]
    fn parse_variant_no_source() {
        let err = CsvError::parse("something bad");
        assert!(err.source().is_none());
    }

    #[test]
    fn io_variant_from_io_error() {
        let io_err = io::Error::new(io::ErrorKind::UnexpectedEof, "unexpected EOF");
        let csv_err: CsvError = io_err.into();
        assert!(matches!(csv_err, CsvError::Io(_)));
    }

    #[test]
    fn io_variant_display_contains_inner_message() {
        let io_err = io::Error::new(io::ErrorKind::UnexpectedEof, "file truncated");
        let csv_err: CsvError = io_err.into();
        assert!(csv_err.to_string().contains("file truncated"));
    }

    #[test]
    fn io_variant_source_is_io_error() {
        let io_err = io::Error::new(io::ErrorKind::PermissionDenied, "denied");
        let csv_err: CsvError = io_err.into();
        assert!(csv_err.source().is_some());
    }

    #[test]
    fn parse_variant_format_string_style() {
        // Java: throw new CSVException("(line %,d) invalid parse sequence", getCurrentLineNumber())
        let line = 42usize;
        let msg = format!("(line {}) invalid parse sequence", line);
        let err = CsvError::parse(msg);
        assert_eq!(err.to_string(), "CSV parse error: (line 42) invalid parse sequence");
    }

    #[test]
    fn parse_eof_before_encapsulated_token_finished() {
        // Java: throw new CSVException("(startline %,d) EOF reached before encapsulated token finished", startLineNumber)
        let start_line = 3usize;
        let msg = format!("(startline {}) EOF reached before encapsulated token finished", start_line);
        let err = CsvError::parse(msg);
        assert!(err.to_string().contains("EOF reached before encapsulated token finished"));
    }

    #[test]
    fn parse_invalid_char_between_token_and_delimiter() {
        // Java: throw new CSVException("Invalid character between encapsulated token and delimiter at line: %,d, position: %,d", ...)
        let msg = format!("Invalid character between encapsulated token and delimiter at line: {}, position: {}", 7, 12);
        let err = CsvError::parse(msg);
        assert!(err.to_string().contains("Invalid character between encapsulated token and delimiter"));
    }

    #[test]
    fn parse_eof_while_processing_escape() {
        // Java: throw new CSVException("EOF while processing escape sequence")
        let err = CsvError::parse("EOF while processing escape sequence");
        assert_eq!(err.to_string(), "CSV parse error: EOF while processing escape sequence");
    }

    #[test]
    fn parse_unexpected_token_type() {
        // Java: throw new CSVException("Unexpected Token type: %s", reusableToken.type)
        let msg = format!("Unexpected Token type: {}", "EOF");
        let err = CsvError::parse(msg);
        assert!(err.to_string().contains("Unexpected Token type: EOF"));
    }

    #[test]
    fn implements_std_error() {
        fn accepts_error(_: &dyn Error) {}
        let err = CsvError::parse("test");
        accepts_error(&err);
        let io_err: CsvError = io::Error::new(io::ErrorKind::Other, "test").into();
        accepts_error(&io_err);
    }

    #[test]
    fn debug_impl_works() {
        let err = CsvError::parse("debug test");
        let s = format!("{:?}", err);
        assert!(s.contains("Parse"));
    }

    #[test]
    fn io_debug_impl_works() {
        let csv_err: CsvError = io::Error::new(io::ErrorKind::Other, "x").into();
        let s = format!("{:?}", csv_err);
        assert!(s.contains("Io"));
    }
}
