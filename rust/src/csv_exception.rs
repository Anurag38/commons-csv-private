use std::fmt;

/// Error type for all fallible CSV operations.
///
/// Maps from `CSVException` (and its `IOException` super-type) in the Java reference.
#[derive(Debug)]
pub enum CsvError {
    /// Wraps an underlying I/O failure.
    Io(std::io::Error),
    /// Signals a parse or format error with a human-readable message.
    Parse(String),
    /// General CSV error with a message (direct equivalent of `new CSVException(format, args)`).
    Message(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Io(e) => write!(f, "I/O error: {e}"),
            CsvError::Parse(msg) => write!(f, "CSV parse error: {msg}"),
            CsvError::Message(msg) => write!(f, "CSV error: {msg}"),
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

impl CsvError {
    /// Construct a `Message` variant using a format string, mirroring
    /// `new CSVException(format, args)` from the Java reference.
    pub fn message(msg: impl Into<String>) -> Self {
        CsvError::Message(msg.into())
    }

    /// Construct a `Parse` variant with the given message.
    pub fn parse(msg: impl Into<String>) -> Self {
        CsvError::Parse(msg.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn display_io_variant() {
        let io_err = io::Error::new(io::ErrorKind::NotFound, "file missing");
        let err = CsvError::from(io_err);
        let s = err.to_string();
        assert!(s.contains("I/O error"), "unexpected display: {s}");
        assert!(s.contains("file missing"), "unexpected display: {s}");
    }

    #[test]
    fn display_parse_variant() {
        let err = CsvError::parse("unexpected quote at line 3");
        let s = err.to_string();
        assert!(s.contains("CSV parse error"), "unexpected display: {s}");
        assert!(s.contains("unexpected quote"), "unexpected display: {s}");
    }

    #[test]
    fn display_message_variant() {
        let err = CsvError::message("column count mismatch");
        let s = err.to_string();
        assert!(s.contains("CSV error"), "unexpected display: {s}");
        assert!(s.contains("column count mismatch"), "unexpected display: {s}");
    }

    #[test]
    fn from_io_error() {
        let io_err = io::Error::new(io::ErrorKind::PermissionDenied, "access denied");
        let csv_err: CsvError = io_err.into();
        assert!(matches!(csv_err, CsvError::Io(_)));
    }

    #[test]
    fn error_trait_source_for_io() {
        let io_err = io::Error::new(io::ErrorKind::Other, "raw");
        let csv_err = CsvError::Io(io_err);
        assert!(std::error::Error::source(&csv_err).is_some());
    }

    #[test]
    fn error_trait_source_for_non_io() {
        let err = CsvError::parse("bad");
        assert!(std::error::Error::source(&err).is_none());
    }

    #[test]
    fn result_return_type_compiles() {
        fn parse_csv() -> Result<(), CsvError> {
            Err(CsvError::message("failed"))
        }
        assert!(parse_csv().is_err());
    }

    #[test]
    fn question_mark_operator_from_io() {
        fn read_csv() -> Result<(), CsvError> {
            let _: Vec<u8> = std::fs::read("/nonexistent/path/xyz.csv")?;
            Ok(())
        }
        assert!(read_csv().is_err());
    }
}
