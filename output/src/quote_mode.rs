// Port of QuoteMode.java

use serde::{Deserialize, Serialize};

/// Defines quoting behavior when printing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum QuoteMode {
    /// Quotes all fields.
    All,
    /// Quotes all non-null fields.
    AllNonNull,
    /// Quotes fields which contain special characters such as the field
    /// delimiter, quote character, or any of the characters in the line
    /// separator string.
    Minimal,
    /// Quotes all non-numeric fields.
    NonNumeric,
    /// Never quotes fields. When the delimiter occurs in data, the printer
    /// prefixes it with the escape character. If the escape character is not
    /// set, format validation throws an exception.
    None,
}
