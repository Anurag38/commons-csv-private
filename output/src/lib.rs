// Apache Commons CSV — Rust port
// Module registry and public re-exports.

pub mod constants;
pub mod token;
pub mod quote_mode;
pub mod format;
pub mod reader;
pub mod lexer;
pub mod record;
pub mod parser;
pub mod printer;

pub use format::CSVFormat;
pub use parser::CSVParser;
pub use printer::CSVPrinter;
pub use quote_mode::QuoteMode;
pub use record::CSVRecord;
pub use record::CSVMutableRecord;

use std::fmt;

/// Unified error type for the commons_csv crate.
#[derive(Debug)]
pub enum CsvError {
    /// An I/O error occurred.
    Io(std::io::Error),
    /// A format validation or configuration error.
    InvalidFormat(String),
    /// A parse error.
    Parse(String),
    /// A print error.
    Print(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Io(e) => write!(f, "IO error: {}", e),
            CsvError::InvalidFormat(msg) => write!(f, "Invalid format: {}", msg),
            CsvError::Parse(msg) => write!(f, "Parse error: {}", msg),
            CsvError::Print(msg) => write!(f, "Print error: {}", msg),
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

/// Convenience Result alias.
pub type Result<T> = std::result::Result<T, CsvError>;
