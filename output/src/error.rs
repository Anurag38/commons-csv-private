use std::fmt;

#[derive(Debug)]
pub enum CsvError {
    Csv(String),
    IllegalArgument(String),
    IllegalState(String),
    Io(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Csv(msg) => write!(f, "CSV error: {}", msg),
            CsvError::IllegalArgument(msg) => write!(f, "Illegal argument: {}", msg),
            CsvError::IllegalState(msg) => write!(f, "Illegal state: {}", msg),
            CsvError::Io(msg) => write!(f, "IO error: {}", msg),
        }
    }
}

impl std::error::Error for CsvError {}

impl From<std::io::Error> for CsvError {
    fn from(e: std::io::Error) -> Self {
        CsvError::Io(e.to_string())
    }
}

impl CsvError {
    pub fn kind(&self) -> &'static str {
        match self {
            CsvError::Csv(_) => "csv",
            CsvError::IllegalArgument(_) => "illegal_argument",
            CsvError::IllegalState(_) => "illegal_state",
            CsvError::Io(_) => "io",
        }
    }
}
