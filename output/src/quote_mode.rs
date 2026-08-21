/// Defines quoting behavior when printing (ported from QuoteMode.java).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuoteMode {
    /// Quotes all fields.
    ALL,
    /// Quotes all non-null fields; null fields produce an empty string.
    ALL_NON_NULL,
    /// Quotes fields only when required to avoid ambiguity (default).
    MINIMAL,
    /// Quotes all non-numeric fields.
    NON_NUMERIC,
    /// Never quotes fields. When the delimiter occurs in data, the behavior is undefined.
    NONE,
}
