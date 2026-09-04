use serde::{Deserialize, Serialize};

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
