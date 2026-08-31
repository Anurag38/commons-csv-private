use serde::{Deserialize, Serialize};

/// Enumerates quoting behavior for CSV output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum QuoteMode {
    /// Quotes all fields.
    All,
    /// Quotes all non-null fields.
    AllNonNull,
    /// Quotes fields that contain special characters (delimiter, quote char, line separator chars).
    Minimal,
    /// Quotes all non-numeric fields.
    NonNumeric,
    /// Never quotes fields; uses escape character when delimiter appears in data.
    None,
}

impl std::fmt::Display for QuoteMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            QuoteMode::All => "ALL",
            QuoteMode::AllNonNull => "ALL_NON_NULL",
            QuoteMode::Minimal => "MINIMAL",
            QuoteMode::NonNumeric => "NON_NUMERIC",
            QuoteMode::None => "NONE",
        };
        f.write_str(s)
    }
}

impl std::str::FromStr for QuoteMode {
    type Err = crate::error::CsvError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "ALL" => Ok(QuoteMode::All),
            "ALL_NON_NULL" => Ok(QuoteMode::AllNonNull),
            "MINIMAL" => Ok(QuoteMode::Minimal),
            "NON_NUMERIC" => Ok(QuoteMode::NonNumeric),
            "NONE" => Ok(QuoteMode::None),
            _ => Err(crate::error::CsvError::InvalidInput(format!("Unknown QuoteMode: {s}"))),
        }
    }
}
