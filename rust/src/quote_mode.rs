/// Enumerates quoting behavior for CSV output.
#[allow(clippy::upper_case_acronyms, non_camel_case_types)]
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
    fn all_variants_exist() {
        let _ = QuoteMode::ALL;
        let _ = QuoteMode::ALL_NON_NULL;
        let _ = QuoteMode::MINIMAL;
        let _ = QuoteMode::NON_NUMERIC;
        let _ = QuoteMode::NONE;
    }

    #[test]
    fn variants_are_pairwise_distinct() {
        let variants = [
            QuoteMode::ALL,
            QuoteMode::ALL_NON_NULL,
            QuoteMode::MINIMAL,
            QuoteMode::NON_NUMERIC,
            QuoteMode::NONE,
        ];
        for i in 0..variants.len() {
            for j in 0..variants.len() {
                if i == j {
                    assert_eq!(variants[i], variants[j]);
                } else {
                    assert_ne!(variants[i], variants[j]);
                }
            }
        }
    }

    #[test]
    fn debug_round_trip() {
        assert_eq!(format!("{:?}", QuoteMode::ALL), "ALL");
        assert_eq!(format!("{:?}", QuoteMode::ALL_NON_NULL), "ALL_NON_NULL");
        assert_eq!(format!("{:?}", QuoteMode::MINIMAL), "MINIMAL");
        assert_eq!(format!("{:?}", QuoteMode::NON_NUMERIC), "NON_NUMERIC");
        assert_eq!(format!("{:?}", QuoteMode::NONE), "NONE");
    }

    #[test]
    fn copy_semantics() {
        let original = QuoteMode::MINIMAL;
        let copied = original;
        // Both are usable after copy (no move)
        assert_eq!(original, QuoteMode::MINIMAL);
        assert_eq!(copied, QuoteMode::MINIMAL);
        assert_eq!(original, copied);
    }

    #[test]
    fn clone_equals_original() {
        let variants = [
            QuoteMode::ALL,
            QuoteMode::ALL_NON_NULL,
            QuoteMode::MINIMAL,
            QuoteMode::NON_NUMERIC,
            QuoteMode::NONE,
        ];
        for v in variants {
            assert_eq!(v.clone(), v);
        }
    }
}
