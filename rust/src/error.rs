use std::fmt;

/// Crate-wide error type mapping Java CSV exceptions to Rust idioms.
///
/// | Java exception            | Variant              |
/// |---------------------------|----------------------|
/// | `IOException`             | `Io`                 |
/// | `IllegalArgumentException`| `IllegalArgument`    |
/// | `IllegalStateException`   | `IllegalState`       |
/// | `IOException` (parse)     | `ParseError`         |
#[derive(Debug)]
pub enum CsvError {
    /// Wraps `std::io::Error` (Java `IOException`).
    Io(std::io::Error),
    /// Invalid argument supplied by the caller (Java `IllegalArgumentException`).
    IllegalArgument(String),
    /// Internal state violated (Java `IllegalStateException`).
    IllegalState(String),
    /// Malformed CSV data encountered during parsing (Java parse-related `IOException`).
    ParseError(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Io(e) => write!(f, "IO error: {e}"),
            CsvError::IllegalArgument(msg) => write!(f, "Illegal argument: {msg}"),
            CsvError::IllegalState(msg) => write!(f, "Illegal state: {msg}"),
            CsvError::ParseError(msg) => write!(f, "Parse error: {msg}"),
        }
    }
}

impl std::error::Error for CsvError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CsvError::Io(e) => Some(e),
            _ => None,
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
    use std::io;

    #[test]
    fn display_io() {
        let e = CsvError::Io(io::Error::new(io::ErrorKind::UnexpectedEof, "eof"));
        assert!(e.to_string().contains("IO error"));
        assert!(e.to_string().contains("eof"));
    }

    #[test]
    fn display_illegal_argument() {
        let e = CsvError::IllegalArgument("bad delimiter".to_string());
        assert_eq!(e.to_string(), "Illegal argument: bad delimiter");
    }

    #[test]
    fn display_illegal_state() {
        let e = CsvError::IllegalState("unexpected token".to_string());
        assert_eq!(e.to_string(), "Illegal state: unexpected token");
    }

    #[test]
    fn display_parse_error() {
        let e = CsvError::ParseError("(line 5) invalid parse sequence".to_string());
        assert!(e.to_string().contains("Parse error"));
        assert!(e.to_string().contains("line 5"));
    }

    #[test]
    fn from_io_error() {
        let io_err = io::Error::new(io::ErrorKind::NotFound, "file not found");
        let csv_err: CsvError = io_err.into();
        assert!(matches!(csv_err, CsvError::Io(_)));
    }

    #[test]
    fn error_trait_source_io() {
        use std::error::Error;
        let io_err = io::Error::new(io::ErrorKind::Other, "underlying");
        let csv_err = CsvError::Io(io_err);
        assert!(csv_err.source().is_some());
    }

    #[test]
    fn error_trait_source_others_none() {
        use std::error::Error;
        let e = CsvError::IllegalArgument("x".to_string());
        assert!(e.source().is_none());
        let e = CsvError::IllegalState("x".to_string());
        assert!(e.source().is_none());
        let e = CsvError::ParseError("x".to_string());
        assert!(e.source().is_none());
    }

    #[test]
    fn question_mark_operator_converts_io() {
        fn try_io() -> Result<(), CsvError> {
            let err = io::Error::new(io::ErrorKind::PermissionDenied, "denied");
            Err(err)?
        }
        assert!(matches!(try_io(), Err(CsvError::Io(_))));
    }
}
