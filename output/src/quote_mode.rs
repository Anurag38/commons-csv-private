//! Quote mode variants for CSV output, ported from
//! [`org.apache.commons.csv.QuoteMode`](https://commons.apache.org/proper/commons-csv/apidocs/org/apache/commons/csv/QuoteMode.html).
//!
//! Each variant controls when field values are surrounded with the configured
//! quote character during formatting, mirroring the behavior of the Java
//! reference implementation exactly.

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
