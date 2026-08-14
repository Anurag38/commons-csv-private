/// Enumerates quoting behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteMode {
    /// Quotes all fields.
    ALL,

    /// Quotes all non-null fields.
    ALL_NON_NULL,

    /// Quotes fields that contain special characters such as a field delimiter, quote character,
    /// or any of the characters in the line separator string.
    MINIMAL,

    /// Quotes all non-numeric fields.
    NON_NUMERIC,

    /// Never quotes fields. When the delimiter occurs in data, the printer prefixes it with the
    /// escape character. If the escape character is not set, format validation throws an exception.
    NONE,
}

#[cfg(test)]
mod tests {
    use super::QuoteMode;

    #[test]
    fn test_variants_exist_and_equality() {
        assert_eq!(QuoteMode::ALL, QuoteMode::ALL);
        assert_eq!(QuoteMode::ALL_NON_NULL, QuoteMode::ALL_NON_NULL);
        assert_eq!(QuoteMode::MINIMAL, QuoteMode::MINIMAL);
        assert_eq!(QuoteMode::NON_NUMERIC, QuoteMode::NON_NUMERIC);
        assert_eq!(QuoteMode::NONE, QuoteMode::NONE);
    }

    #[test]
    fn test_variants_inequality() {
        assert_ne!(QuoteMode::ALL, QuoteMode::MINIMAL);
        assert_ne!(QuoteMode::MINIMAL, QuoteMode::NONE);
        assert_ne!(QuoteMode::ALL_NON_NULL, QuoteMode::NON_NUMERIC);
    }

    #[test]
    fn test_copy_semantics() {
        let a = QuoteMode::ALL;
        let b = a; // Copy
        assert_eq!(a, b);

        let c = QuoteMode::NONE;
        let d = c;
        assert_eq!(c, d);
    }

    #[test]
    fn test_clone() {
        let a = QuoteMode::MINIMAL;
        let b = a.clone();
        assert_eq!(a, b);
    }

    #[test]
    fn test_debug() {
        assert_eq!(format!("{:?}", QuoteMode::ALL), "ALL");
        assert_eq!(format!("{:?}", QuoteMode::ALL_NON_NULL), "ALL_NON_NULL");
        assert_eq!(format!("{:?}", QuoteMode::MINIMAL), "MINIMAL");
        assert_eq!(format!("{:?}", QuoteMode::NON_NUMERIC), "NON_NUMERIC");
        assert_eq!(format!("{:?}", QuoteMode::NONE), "NONE");
    }

    #[test]
    fn test_ordering_via_array() {
        // Verify all five variants in the reference order: ALL, ALL_NON_NULL, MINIMAL, NON_NUMERIC, NONE
        let variants = [
            QuoteMode::ALL,
            QuoteMode::ALL_NON_NULL,
            QuoteMode::MINIMAL,
            QuoteMode::NON_NUMERIC,
            QuoteMode::NONE,
        ];
        assert_eq!(variants.len(), 5);
        assert_eq!(variants[0], QuoteMode::ALL);
        assert_eq!(variants[1], QuoteMode::ALL_NON_NULL);
        assert_eq!(variants[2], QuoteMode::MINIMAL);
        assert_eq!(variants[3], QuoteMode::NON_NUMERIC);
        assert_eq!(variants[4], QuoteMode::NONE);
    }
}
