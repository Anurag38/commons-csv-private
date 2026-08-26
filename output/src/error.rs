use std::fmt;

/// CSV error type mirroring the Java exception hierarchy.
#[derive(Debug)]
pub enum CsvError {
    /// Corresponds to Java's IllegalArgumentException.
    IllegalArgument(String),
    /// Corresponds to Java's IllegalStateException.
    IllegalState(String),
    /// Corresponds to Java's IOException (parse/I/O failures).
    Io(String),
    /// Corresponds to Java's UncheckedIOException.
    UncheckedIo(String),
}

impl CsvError {
    /// Returns the Java simple class name for this error (used in CLI output).
    pub fn java_class_name(&self) -> &str {
        match self {
            CsvError::IllegalArgument(_) => "IllegalArgumentException",
            CsvError::IllegalState(_) => "IllegalStateException",
            CsvError::Io(_) => "IOException",
            CsvError::UncheckedIo(_) => "UncheckedIOException",
        }
    }

    /// Returns the error message.
    pub fn message(&self) -> &str {
        match self {
            CsvError::IllegalArgument(m) => m,
            CsvError::IllegalState(m) => m,
            CsvError::Io(m) => m,
            CsvError::UncheckedIo(m) => m,
        }
    }
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.java_class_name(), self.message())
    }
}

impl std::error::Error for CsvError {}

impl From<std::io::Error> for CsvError {
    fn from(e: std::io::Error) -> Self {
        CsvError::Io(e.to_string())
    }
}

/// Convenience Result alias.
pub type CsvResult<T> = Result<T, CsvError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_java_class_names() {
        assert_eq!(
            CsvError::IllegalArgument("x".into()).java_class_name(),
            "IllegalArgumentException"
        );
        assert_eq!(
            CsvError::IllegalState("x".into()).java_class_name(),
            "IllegalStateException"
        );
        assert_eq!(
            CsvError::Io("x".into()).java_class_name(),
            "IOException"
        );
        assert_eq!(
            CsvError::UncheckedIo("x".into()).java_class_name(),
            "UncheckedIOException"
        );
    }

    #[test]
    fn test_display() {
        let e = CsvError::IllegalArgument("bad value".into());
        let s = format!("{}", e);
        assert!(s.contains("IllegalArgumentException"));
        assert!(s.contains("bad value"));
    }

    #[test]
    fn test_from_io_error() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "not found");
        let csv_err: CsvError = io_err.into();
        assert_eq!(csv_err.java_class_name(), "IOException");
    }
}
