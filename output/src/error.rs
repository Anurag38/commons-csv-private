use std::fmt;

/// Errors from the CSV library, mirroring Java exceptions.
#[derive(Debug)]
pub enum CsvError {
    /// Mirrors IllegalArgumentException
    IllegalArgument { msg: String },
    /// Mirrors IOException
    Io { msg: String },
    /// Mirrors IllegalStateException
    IllegalState { msg: String },
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::IllegalArgument { msg } => write!(f, "IllegalArgumentException: {}", msg),
            CsvError::Io { msg } => write!(f, "IOException: {}", msg),
            CsvError::IllegalState { msg } => write!(f, "IllegalStateException: {}", msg),
        }
    }
}

impl std::error::Error for CsvError {}

impl From<std::io::Error> for CsvError {
    fn from(e: std::io::Error) -> Self {
        CsvError::Io { msg: e.to_string() }
    }
}

pub type Result<T> = std::result::Result<T, CsvError>;
