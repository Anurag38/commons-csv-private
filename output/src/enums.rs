/// Enumerates quoting behavior for output.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QuoteMode {
    /// Quotes all fields.
    ALL,
    /// Quotes all non-null fields.
    ALL_NON_NULL,
    /// Quotes fields that contain special characters.
    MINIMAL,
    /// Quotes all non-numeric fields.
    NON_NUMERIC,
    /// Never quotes fields.
    NONE,
}

/// Enumerates how duplicate header fields should be handled.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DuplicateHeaderMode {
    /// Allows all duplicate headers.
    ALLOW_ALL,
    /// Allows duplicate headers only if they're empty, blank, or null strings.
    ALLOW_EMPTY,
    /// Disallows duplicate headers entirely.
    DISALLOW,
}
