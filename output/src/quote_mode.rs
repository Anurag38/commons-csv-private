use crate::CsvError;

#[derive(Debug, Clone, PartialEq)]
pub enum QuoteMode {
    All,
    AllNonNull,
    Minimal,
    NonNumeric,
    None,
}

impl QuoteMode {
    pub fn name(&self) -> &str {
        match self {
            QuoteMode::All => "ALL",
            QuoteMode::AllNonNull => "ALL_NON_NULL",
            QuoteMode::Minimal => "MINIMAL",
            QuoteMode::NonNumeric => "NON_NUMERIC",
            QuoteMode::None => "NONE",
        }
    }

    pub fn from_name(name: &str) -> Result<QuoteMode, CsvError> {
        match name {
            "ALL" => Ok(QuoteMode::All),
            "ALL_NON_NULL" => Ok(QuoteMode::AllNonNull),
            "MINIMAL" => Ok(QuoteMode::Minimal),
            "NON_NUMERIC" => Ok(QuoteMode::NonNumeric),
            "NONE" => Ok(QuoteMode::None),
            _ => Err(CsvError::IllegalArgument(format!("Unknown QuoteMode: {}", name))),
        }
    }
}
