/// Defines quoting behavior when printing.
/// Port of QuoteMode.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuoteMode {
    /// Quotes all fields.
    ALL,
    /// Quotes all non-null fields.
    ALL_NON_NULL,
    /// Quotes fields which contain special characters.
    MINIMAL,
    /// Quotes all non-numeric fields.
    NON_NUMERIC,
    /// Never quotes fields.
    NONE,
}
