use std::fmt;

/// Errors that can occur during CSV parsing or printing.
#[derive(Debug)]
pub enum CsvError {
    Io(std::io::Error),
    InvalidFormat(String),
    IllegalArgument(String),
    IllegalState(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Io(e) => write!(f, "IO error: {}", e),
            CsvError::InvalidFormat(s) => write!(f, "Invalid format: {}", s),
            CsvError::IllegalArgument(s) => write!(f, "Illegal argument: {}", s),
            CsvError::IllegalState(s) => write!(f, "Illegal state: {}", s),
        }
    }
}

impl std::error::Error for CsvError {}

impl From<std::io::Error> for CsvError {
    fn from(e: std::io::Error) -> Self {
        CsvError::Io(e)
    }
}
