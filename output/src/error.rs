use std::fmt;

/// CSV error type mirroring Java throw sites.
#[derive(Debug, Clone)]
pub enum CsvError {
    Io(String),
    IllegalArgument(String),
    IllegalState(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Io(msg) => write!(f, "{}", msg),
            CsvError::IllegalArgument(msg) => write!(f, "{}", msg),
            CsvError::IllegalState(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for CsvError {}
