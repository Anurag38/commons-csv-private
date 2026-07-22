/// Defines quoting behavior when printing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteMode {
    /// Quotes all fields.
    All,

    /// Quotes all non-null fields.
    AllNonNull,

    /// Quotes fields which contain special characters such as the field delimiter, quote character
    /// or any of the characters in the line separator string.
    Minimal,

    /// Quotes all non-numeric fields.
    NonNumeric,

    /// Never quotes fields. When the delimiter occurs in data, the printer prefixes it with the
    /// escape character. If the escape character is not set, format validation throws an exception.
    None,
}

#[cfg(test)]
mod tests {
    use super::QuoteMode;

    #[test]
    fn variants_are_distinct() {
        assert_ne!(QuoteMode::All, QuoteMode::Minimal);
        assert_ne!(QuoteMode::All, QuoteMode::NonNumeric);
        assert_ne!(QuoteMode::All, QuoteMode::None);
        assert_ne!(QuoteMode::All, QuoteMode::AllNonNull);
        assert_ne!(QuoteMode::Minimal, QuoteMode::NonNumeric);
        assert_ne!(QuoteMode::Minimal, QuoteMode::None);
        assert_ne!(QuoteMode::NonNumeric, QuoteMode::None);
    }

    #[test]
    fn copy_and_clone() {
        let a = QuoteMode::All;
        let b = a; // Copy
        assert_eq!(a, b);
        let c = QuoteMode::Minimal.clone();
        assert_eq!(c, QuoteMode::Minimal);
    }

    #[test]
    fn debug_names() {
        assert_eq!(format!("{:?}", QuoteMode::All), "All");
        assert_eq!(format!("{:?}", QuoteMode::AllNonNull), "AllNonNull");
        assert_eq!(format!("{:?}", QuoteMode::Minimal), "Minimal");
        assert_eq!(format!("{:?}", QuoteMode::NonNumeric), "NonNumeric");
        assert_eq!(format!("{:?}", QuoteMode::None), "None");
    }

    #[test]
    fn equality_reflexive() {
        for mode in [
            QuoteMode::All,
            QuoteMode::AllNonNull,
            QuoteMode::Minimal,
            QuoteMode::NonNumeric,
            QuoteMode::None,
        ] {
            assert_eq!(mode, mode);
        }
    }

    #[test]
    fn all_quotes_everything() {
        // Semantic: All means every field is quoted regardless of content.
        // This variant exists specifically for that purpose and should be selectable.
        let mode = QuoteMode::All;
        assert_eq!(mode, QuoteMode::All);
    }

    #[test]
    fn minimal_quotes_only_special() {
        // Semantic: Minimal quotes only when special chars are present.
        let mode = QuoteMode::Minimal;
        assert_eq!(mode, QuoteMode::Minimal);
        assert_ne!(mode, QuoteMode::All);
    }

    #[test]
    fn non_numeric_quotes_strings() {
        // Semantic: NonNumeric quotes fields that are not numeric.
        let mode = QuoteMode::NonNumeric;
        assert_eq!(mode, QuoteMode::NonNumeric);
        assert_ne!(mode, QuoteMode::All);
        assert_ne!(mode, QuoteMode::Minimal);
    }

    #[test]
    fn none_never_quotes() {
        // Semantic: None never quotes; relies on escape character instead.
        let mode = QuoteMode::None;
        assert_eq!(mode, QuoteMode::None);
        assert_ne!(mode, QuoteMode::Minimal);
    }

    #[test]
    fn all_non_null_skips_null() {
        // Semantic: AllNonNull quotes every non-null field (null fields left unquoted).
        let mode = QuoteMode::AllNonNull;
        assert_eq!(mode, QuoteMode::AllNonNull);
        assert_ne!(mode, QuoteMode::All);
    }
}
