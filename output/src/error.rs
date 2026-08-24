use std::fmt;

/// Error type for CSV parsing and printing operations.
#[derive(Debug)]
pub enum CsvError {
    /// Validation / configuration error (analogous to Java's IllegalArgumentException).
    Validation(String),
    /// Parse error encountered during CSV parsing.
    Parse(String),
    /// I/O error wrapping std::io::Error.
    Io(std::io::Error),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Validation(msg) => write!(f, "CSV validation error: {}", msg),
            CsvError::Parse(msg) => write!(f, "CSV parse error: {}", msg),
            CsvError::Io(e) => write!(f, "CSV I/O error: {}", e),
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

/// Crate-level Result alias.
pub type Result<T> = std::result::Result<T, CsvError>;
