use std::fmt;

/// Errors that can occur during CSV parsing, formatting, or printing.
#[derive(Debug)]
pub enum CsvError {
    /// Invalid input encountered during parsing.
    InvalidInput(String),
    /// An I/O error occurred.
    Io(std::io::Error),
    /// Format configuration is invalid.
    FormatConfig(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::InvalidInput(msg) => write!(f, "CSVException: {msg}"),
            CsvError::Io(e) => write!(f, "IO error: {e}"),
            CsvError::FormatConfig(msg) => write!(f, "IllegalArgumentException: {msg}"),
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
