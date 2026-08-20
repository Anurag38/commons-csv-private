use std::fmt;
use std::io;

/// CSV error type, mirroring Java's `CSVException` (an `IOException` subclass).
///
/// # Variant mapping from Java exceptions
///
/// | Rust variant                  | Java origin                                      |
/// |-------------------------------|--------------------------------------------------|
/// | `InvalidParseSequence`        | Lexer: unexpected character in parse state       |
/// | `EofInEncapsulatedToken`      | Lexer: EOF reached inside quoted/encapsulated token |
/// | `InvalidCharAfterQuote`       | Lexer: non-delimiter character follows closing quote |
/// | `EofInEscape`                 | Lexer: EOF reached after escape character        |
/// | `DuplicateHeader`             | Parser: duplicate header column name             |
/// | `MissingHeader`               | Parser: expected header column not found         |
/// | `HeaderMappingNotFound`       | CSVRecord: column name not in header map         |
/// | `Io`                          | Wraps an underlying `std::io::Error`             |
/// | `Message`                     | General-purpose formatted message (CSVException) |
#[derive(Debug)]
pub enum CsvError {
    /// Unexpected character encountered during parsing.
    InvalidParseSequence(String),

    /// EOF reached inside an encapsulated (quoted) token.
    EofInEncapsulatedToken(String),

    /// Invalid character after closing quote character.
    InvalidCharAfterQuote(String),

    /// EOF reached after an escape character.
    EofInEscape(String),

    /// Duplicate header column name.
    DuplicateHeader(String),

    /// Expected header column was not found.
    MissingHeader(String),

    /// Attempted to look up a column by name but no header mapping exists.
    HeaderMappingNotFound(String),

    /// Wraps a lower-level I/O error.
    Io(io::Error),

    /// General-purpose error with a formatted message.
    Message(String),
}

impl CsvError {
    /// Constructs a general `CsvError::Message` from a formatted string,
    /// mirroring `new CSVException(format, args)`.
    pub fn new(msg: impl Into<String>) -> Self {
        CsvError::Message(msg.into())
    }

    /// Constructs a `CsvError::Message` using `format!`-style arguments.
    pub fn format(fmt: impl AsRef<str>, args: fmt::Arguments<'_>) -> Self {
        CsvError::Message(format!("{}", args))
    }
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::InvalidParseSequence(msg) => write!(f, "Invalid parse sequence: {}", msg),
            CsvError::EofInEncapsulatedToken(msg) => {
                write!(f, "EOF reached inside encapsulated token: {}", msg)
            }
            CsvError::InvalidCharAfterQuote(msg) => {
                write!(f, "Invalid character after quote: {}", msg)
            }
            CsvError::EofInEscape(msg) => write!(f, "EOF reached after escape: {}", msg),
            CsvError::DuplicateHeader(msg) => write!(f, "Duplicate header: {}", msg),
            CsvError::MissingHeader(msg) => write!(f, "Missing header: {}", msg),
            CsvError::HeaderMappingNotFound(msg) => {
                write!(f, "Header mapping not found: {}", msg)
            }
            CsvError::Io(e) => write!(f, "I/O error: {}", e),
            CsvError::Message(msg) => write!(f, "{}", msg),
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
