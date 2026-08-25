use std::fmt;

/// CSV error type, analogous to Java's CSVException (which extends IOException).
#[derive(Debug)]
pub enum CsvError {
    /// A formatted error message, analogous to CSVException(String format, Object... args).
    Csv(String),
    /// An I/O error.
    Io(std::io::Error),
    /// A parse/format error with context.
    Parse(String),
}

impl CsvError {
    /// Construct a CsvError with a formatted message (mirrors CSVException constructor).
    pub fn new(msg: impl Into<String>) -> Self {
        CsvError::Csv(msg.into())
    }

    /// Construct a CsvError with a format string and arguments (mirrors CSVException(String, Object...)).
    pub fn format(fmt_str: &str, args: fmt::Arguments<'_>) -> Self {
        CsvError::Csv(format!("{}: {}", fmt_str, args))
    }
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Csv(msg) => write!(f, "{}", msg),
            CsvError::Io(e) => write!(f, "IO error: {}", e),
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

/// Convenience Result type for CSV operations.
pub type Result<T> = std::result::Result<T, CsvError>;
