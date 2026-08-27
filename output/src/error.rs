use std::fmt;

/// Errors produced by the CSV library.
///
/// Maps Java's IOException / CSVException / IllegalArgumentException to
/// a single enum so all public APIs return `Result<_, CsvError>`.
#[derive(Debug)]
pub enum CsvError {
    /// I/O failure (maps to Java's IOException).
    Io(std::io::Error),
    /// Invalid format configuration (maps to Java's IllegalArgumentException).
    Format(String),
    /// Parse error (maps to Java's CSVException).
    Parse(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Io(e) => write!(f, "I/O error: {}", e),
            CsvError::Format(msg) => write!(f, "Format error: {}", msg),
            CsvError::Parse(msg) => write!(f, "Parse error: {}", msg),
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
