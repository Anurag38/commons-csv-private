use std::fmt;

/// Error type for CSV parsing and validation errors.
#[derive(Debug)]
pub struct CsvError {
    message: String,
}

impl CsvError {
    /// Create a new CsvError with the given message.
    pub fn new(message: impl Into<String>) -> Self {
        CsvError { message: message.into() }
    }

    /// Create a formatted error message (similar to Java CSVException(format, args)).
    pub fn format(fmt: impl AsRef<str>) -> Self {
        CsvError { message: fmt.as_ref().to_string() }
    }
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for CsvError {}
