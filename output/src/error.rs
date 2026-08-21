use std::fmt;

/// Unified error type for CSV operations (covers CSVException, IllegalArgumentException,
/// IllegalStateException from the Java library).
#[derive(Debug)]
pub enum CsvError {
    /// A CSV parsing or formatting error (maps to Java CSVException / IOException).
    Csv(String),
    /// An illegal argument was supplied (maps to Java IllegalArgumentException).
    IllegalArgument(String),
    /// An illegal state was detected (maps to Java IllegalStateException).
    IllegalState(String),
    /// An I/O error occurred.
    Io(std::io::Error),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Csv(msg) => write!(f, "CSVException: {}", msg),
            CsvError::IllegalArgument(msg) => write!(f, "IllegalArgumentException: {}", msg),
            CsvError::IllegalState(msg) => write!(f, "IllegalStateException: {}", msg),
            CsvError::Io(e) => write!(f, "IOException: {}", e),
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

/// Convenience result alias.
pub type CsvResult<T> = Result<T, CsvError>;
