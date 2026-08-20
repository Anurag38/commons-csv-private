use std::fmt;

/// Errors that can occur during CSV processing.
#[derive(Debug)]
pub enum CsvError {
    /// Parse-time error (analog of CSVException)
    Csv(String),
    /// Invalid argument (format validation, header validation, bad get(name))
    IllegalArgument(String),
    /// Illegal state (get(name) with no header mapping)
    IllegalState(String),
    /// Index out of bounds (get(index) out of range)
    IndexOutOfBounds(String),
}

impl CsvError {
    pub fn error_type(&self) -> &'static str {
        match self {
            CsvError::Csv(_) => "CSVException",
            CsvError::IllegalArgument(_) => "IllegalArgumentException",
            CsvError::IllegalState(_) => "IllegalStateException",
            CsvError::IndexOutOfBounds(_) => "IndexOutOfBounds",
        }
    }
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Csv(msg) => write!(f, "{}", msg),
            CsvError::IllegalArgument(msg) => write!(f, "{}", msg),
            CsvError::IllegalState(msg) => write!(f, "{}", msg),
            CsvError::IndexOutOfBounds(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for CsvError {}
