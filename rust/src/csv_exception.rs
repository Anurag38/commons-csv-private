use std::fmt;

/// Crate-wide error type, analogous to CSVException (extends IOException) in Java.
///
/// Signals a CSV error — e.g. invalid input during parsing or an underlying I/O failure.
#[derive(Debug)]
pub enum CsvError {
    /// A formatted CSV-level error message (analogue of `CSVException(String format, Object... args)`).
    Csv(String),
    /// Wraps an I/O error from the underlying reader/writer.
    Io(std::io::Error),
}

impl CsvError {
    /// Construct a [`CsvError::Csv`] with a formatted message, mirroring
    /// `new CSVException(format, args...)` → `String.format(format, args)`.
    pub fn new(message: impl Into<String>) -> Self {
        CsvError::Csv(message.into())
    }
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Csv(msg) => write!(f, "{}", msg),
            CsvError::Io(e) => write!(f, "{}", e),
        }
    }
}

impl std::error::Error for CsvError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CsvError::Io(e) => Some(e),
            CsvError::Csv(_) => None,
        }
    }
}

impl From<std::io::Error> for CsvError {
    fn from(e: std::io::Error) -> Self {
        CsvError::Io(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;
    use std::io;

    #[test]
    fn csv_variant_stores_message() {
        let err = CsvError::new("invalid token at line 3");
        assert_eq!(err.to_string(), "invalid token at line 3");
    }

    #[test]
    fn csv_variant_formatted_message() {
        // Mirrors Java: new CSVException("Unexpected char: '%s' at pos %d", c, pos)
        let msg = format!("Unexpected char: '{}' at pos {}", 'x', 42);
        let err = CsvError::new(msg);
        assert_eq!(err.to_string(), "Unexpected char: 'x' at pos 42");
    }

    #[test]
    fn io_variant_from_io_error() {
        let io_err = io::Error::new(io::ErrorKind::UnexpectedEof, "eof");
        let err: CsvError = io_err.into();
        match &err {
            CsvError::Io(e) => assert_eq!(e.to_string(), "eof"),
            _ => panic!("expected Io variant"),
        }
        assert!(err.to_string().contains("eof"));
    }

    #[test]
    fn io_variant_source_is_io_error() {
        let io_err = io::Error::new(io::ErrorKind::BrokenPipe, "broken pipe");
        let err: CsvError = io_err.into();
        let source = err.source().expect("should have a source");
        assert_eq!(source.to_string(), "broken pipe");
    }

    #[test]
    fn csv_variant_source_is_none() {
        let err = CsvError::new("some csv error");
        assert!(err.source().is_none());
    }

    #[test]
    fn debug_repr_is_available() {
        let err = CsvError::new("debug test");
        let dbg = format!("{:?}", err);
        assert!(dbg.contains("debug test"));
    }

    #[test]
    fn from_io_error_via_question_mark() {
        fn inner() -> Result<(), CsvError> {
            let io_err = io::Error::new(io::ErrorKind::NotFound, "file not found");
            Err(io_err)?
        }
        let result = inner();
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("file not found"));
        assert!(matches!(err, CsvError::Io(_)));
    }

    #[test]
    fn empty_message() {
        let err = CsvError::new("");
        assert_eq!(err.to_string(), "");
    }
}
