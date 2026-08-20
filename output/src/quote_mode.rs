/// Enumerates quoting behavior (port of QuoteMode.java).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteMode {
    /// Quotes all fields.
    All,
    /// Quotes all non-null fields.
    AllNonNull,
    /// Quotes fields that contain special characters.
    Minimal,
    /// Quotes all non-numeric fields.
    NonNumeric,
    /// Never quotes fields.
    None_,
}
