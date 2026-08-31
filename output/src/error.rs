use std::fmt;
use std::io;

/// CSV error enum (analogue of CSVException.java).
///
/// Error classifications are preserved so the oracle can match by variant name.
#[derive(Debug)]
pub enum CsvError {
    /// Invalid input during parsing (general parse error).
    InvalidFormat(String),
    /// EOF reached before an encapsulated token finished (non-lenient mode).
    UnterminatedEncapsulatedToken(String),
    /// Invalid character found between encapsulated token and delimiter (no trailingData).
    InvalidCharAfterEncapsulatedToken(String),
    /// EOF while processing an escape sequence.
    EofWhileProcessingEscape(String),
    /// Missing header name when allowMissingColumnNames is false.
    MissingColumnName(String),
    /// Duplicate header name violates DISALLOW / ALLOW_EMPTY policy.
    DuplicateHeader(String),
    /// Configuration validation error (e.g. quote == delimiter).
    InvalidConfig(String),
    /// Underlying I/O error.
    Io(io::Error),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::InvalidFormat(msg) => write!(f, "InvalidFormat: {}", msg),
            CsvError::UnterminatedEncapsulatedToken(msg) => {
                write!(f, "UnterminatedEncapsulatedToken: {}", msg)
            }
            CsvError::InvalidCharAfterEncapsulatedToken(msg) => {
                write!(f, "InvalidCharAfterEncapsulatedToken: {}", msg)
            }
            CsvError::EofWhileProcessingEscape(msg) => {
                write!(f, "EofWhileProcessingEscape: {}", msg)
            }
            CsvError::MissingColumnName(msg) => write!(f, "MissingColumnName: {}", msg),
            CsvError::DuplicateHeader(msg) => write!(f, "DuplicateHeader: {}", msg),
            CsvError::InvalidConfig(msg) => write!(f, "InvalidConfig: {}", msg),
            CsvError::Io(e) => write!(f, "Io: {}", e),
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
