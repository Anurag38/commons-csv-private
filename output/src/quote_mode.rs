/// Enumerates quoting behavior for CSV output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteMode {
    /// Quotes all fields.
    All,
    /// Quotes all non-null fields.
    AllNonNull,
    /// Quotes fields that contain special characters (delimiter, quote, line separator).
    Minimal,
    /// Quotes all non-numeric fields.
    NonNumeric,
    /// Never quotes fields; uses escape character for special characters instead.
    None,
}
