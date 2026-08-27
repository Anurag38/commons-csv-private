/// Enumerates quoting behavior when writing CSV.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuoteMode {
    /// Quotes all fields.
    All,
    /// Quotes all non-null fields.
    AllNonNull,
    /// Quotes fields that contain special characters such as a delimiter,
    /// quote character, or any character in the line separator string.
    Minimal,
    /// Quotes all non-numeric fields.
    NonNumeric,
    /// Never quotes fields. When the delimiter occurs in data, the printer
    /// prefixes it with the escape character. If the escape character is not
    /// set, format validation returns an error.
    None,
}
