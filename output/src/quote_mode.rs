/// Controls when fields are quoted — mirrors Java QuoteMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuoteMode {
    /// Quotes all fields. Java: ALL.
    All,
    /// Quotes all non-null fields. Java: ALL_NON_NULL.
    AllNonNull,
    /// Quotes fields which contain special characters (default). Java: MINIMAL.
    Minimal,
    /// Quotes all non-numeric fields. Java: NON_NUMERIC.
    NonNumeric,
    /// Never quotes fields. Java: NONE.
    None_,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_variants_exist() {
        // All five Java variants must be present
        let _ = QuoteMode::All;
        let _ = QuoteMode::AllNonNull;
        let _ = QuoteMode::Minimal;
        let _ = QuoteMode::NonNumeric;
        let _ = QuoteMode::None_;
    }

    #[test]
    fn test_equality() {
        assert_eq!(QuoteMode::All, QuoteMode::All);
        assert_ne!(QuoteMode::All, QuoteMode::None_);
    }

    #[test]
    fn test_copy() {
        let a = QuoteMode::Minimal;
        let b = a;
        assert_eq!(a, b);
    }
}
