use std::fmt;

/// Errors that can occur during CSV parsing or printing.
#[derive(Debug)]
pub enum CsvError {
    /// Wraps an I/O error.
    Io(std::io::Error),
    /// Equivalent to Java's IllegalArgumentException.
    IllegalArgument(String),
    /// Equivalent to Java's IllegalStateException.
    IllegalState(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Io(e) => write!(f, "IOException: {}", e),
            CsvError::IllegalArgument(msg) => write!(f, "IllegalArgumentException: {}", msg),
            CsvError::IllegalState(msg) => write!(f, "IllegalStateException: {}", msg),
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
    /// Returns the Java exception simple-name token for the differential dumper.
    /// Used to produce `{"error": "<token>"}` output matching the Java reference.
    pub fn java_exception_name(&self) -> &'static str {
        match self {
            CsvError::Io(_) => "IOException",
            CsvError::IllegalArgument(_) => "IllegalArgumentException",
            CsvError::IllegalState(_) => "IllegalStateException",
        }
    }
}
