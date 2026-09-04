use serde::{Deserialize, Serialize};
use std::str::FromStr;
use crate::error::CsvError;

/// Defines quoting behavior when printing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QuoteMode {
    /// Quotes all fields.
    All,
    /// Quotes all non-null fields.
    AllNonNull,
    /// Quotes fields which contain special characters.
    Minimal,
    /// Quotes all non-numeric fields.
    NonNumeric,
    /// Never quotes fields.
    None,
}

impl QuoteMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            QuoteMode::All => "ALL",
            QuoteMode::AllNonNull => "ALL_NON_NULL",
            QuoteMode::Minimal => "MINIMAL",
            QuoteMode::NonNumeric => "NON_NUMERIC",
            QuoteMode::None => "NONE",
        }
    }
}

impl FromStr for QuoteMode {
    type Err = CsvError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "ALL" => Ok(QuoteMode::All),
            "ALL_NON_NULL" => Ok(QuoteMode::AllNonNull),
            "MINIMAL" => Ok(QuoteMode::Minimal),
            "NON_NUMERIC" => Ok(QuoteMode::NonNumeric),
            "NONE" => Ok(QuoteMode::None),
            _ => Err(CsvError::IllegalArgument(format!("Unknown QuoteMode: {}", s))),
        }
    }
}

impl std::fmt::Display for QuoteMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
