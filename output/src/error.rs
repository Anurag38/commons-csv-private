use std::fmt;
use std::io;

/// Errors that can occur during CSV parsing or printing.
#[derive(Debug)]
pub enum CsvError {
    /// An I/O error occurred.
    Io(io::Error),

    /// Invalid character found between an encapsulated token and the delimiter.
    /// Java: "Invalid char between encapsulated token and delimiter"
    InvalidCharAfterEncapsulatedToken(char),

    /// End of file reached before the closing quote character.
    /// Java: "EOF reached before encapsulated token finished"
    EofBeforeClosingQuote,

    /// End of file reached while processing an escape sequence.
    /// Java: "EOF whilst processing escape sequence"
    EofInEscapeSequence,

    /// Invalid format configuration (mirrors Java's IllegalArgumentException at construction).
    InvalidFormat(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Io(e) => write!(f, "I/O error: {}", e),
            CsvError::InvalidCharAfterEncapsulatedToken(c) => {
                write!(f, "Invalid char '{}' between encapsulated token and delimiter", c)
            }
            CsvError::EofBeforeClosingQuote => {
                write!(f, "EOF reached before encapsulated token finished (missing closing quote)")
            }
            CsvError::EofInEscapeSequence => {
                write!(f, "EOF whilst processing escape sequence")
            }
            CsvError::InvalidFormat(msg) => {
                write!(f, "Invalid CSV format: {}", msg)
            }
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

impl From<io::Error> for CsvError {
    fn from(e: io::Error) -> Self {
        CsvError::Io(e)
    }
}

/// Convenience Result alias for CSV operations.
pub type Result<T> = std::result::Result<T, CsvError>;
