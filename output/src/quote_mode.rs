/// Enumerates quoting behavior for CSV output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuoteMode {
    /// Quotes all fields.
    All,
    /// Quotes all non-null fields.
    AllNonNull,
    /// Quotes fields that contain special characters (delimiter, quote, line separators, etc.).
    Minimal,
    /// Quotes all non-numeric fields.
    NonNumeric,
    /// Never quotes fields; uses escape character instead.
    None_,
}
