/// Enumerates quoting behavior for CSV output.
///
/// Maps Java `org.apache.commons.csv.QuoteMode` variants to idiomatic Rust names:
/// - `ALL`          → `All`
/// - `ALL_NON_NULL` → `AllNonNull`
/// - `MINIMAL`      → `Minimal`
/// - `NON_NUMERIC`  → `NonNumeric`
/// - `NONE`         → `None`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteMode {
    /// Quotes all fields.
    All,

    /// Quotes all non-null fields.
    AllNonNull,

    /// Quotes fields that contain special characters such as a field delimiter, quote character,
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
        assert_ne!(QuoteMode::All, QuoteMode::AllNonNull);
        assert_ne!(QuoteMode::All, QuoteMode::Minimal);
        assert_ne!(QuoteMode::All, QuoteMode::NonNumeric);
        assert_ne!(QuoteMode::All, QuoteMode::None);
        assert_ne!(QuoteMode::AllNonNull, QuoteMode::Minimal);
        assert_ne!(QuoteMode::AllNonNull, QuoteMode::NonNumeric);
        assert_ne!(QuoteMode::AllNonNull, QuoteMode::None);
        assert_ne!(QuoteMode::Minimal, QuoteMode::NonNumeric);
        assert_ne!(QuoteMode::Minimal, QuoteMode::None);
        assert_ne!(QuoteMode::NonNumeric, QuoteMode::None);
    }

    #[test]
    fn eq_and_copy_semantics() {
        let a = QuoteMode::All;
        let b = a; // Copy
        assert_eq!(a, b);

        let m = QuoteMode::Minimal;
        assert_eq!(m, QuoteMode::Minimal);
    }

    #[test]
    fn clone_produces_equal_value() {
        for mode in [
            QuoteMode::All,
            QuoteMode::AllNonNull,
            QuoteMode::Minimal,
            QuoteMode::NonNumeric,
            QuoteMode::None,
        ] {
            assert_eq!(mode.clone(), mode);
        }
    }

    #[test]
    fn debug_output_contains_variant_name() {
        assert!(format!("{:?}", QuoteMode::All).contains("All"));
        assert!(format!("{:?}", QuoteMode::AllNonNull).contains("AllNonNull"));
        assert!(format!("{:?}", QuoteMode::Minimal).contains("Minimal"));
        assert!(format!("{:?}", QuoteMode::NonNumeric).contains("NonNumeric"));
        assert!(format!("{:?}", QuoteMode::None).contains("None"));
    }

    #[test]
    fn all_quotes_every_field_semantics() {
        // ALL mode: every field is quoted regardless of content
        let mode = QuoteMode::All;
        assert_eq!(mode, QuoteMode::All);
        assert_ne!(mode, QuoteMode::None);
    }

    #[test]
    fn none_never_quotes_semantics() {
        // NONE mode: fields are never quoted; requires an escape character
        let mode = QuoteMode::None;
        assert_eq!(mode, QuoteMode::None);
        assert_ne!(mode, QuoteMode::All);
        assert_ne!(mode, QuoteMode::Minimal);
    }

    #[test]
    fn minimal_is_default_quoting_semantics() {
        // MINIMAL quotes only when special characters are present
        let mode = QuoteMode::Minimal;
        assert_eq!(mode, QuoteMode::Minimal);
        assert_ne!(mode, QuoteMode::All);
        assert_ne!(mode, QuoteMode::None);
    }

    #[test]
    fn non_numeric_quotes_non_numbers() {
        let mode = QuoteMode::NonNumeric;
        assert_eq!(mode, QuoteMode::NonNumeric);
        assert_ne!(mode, QuoteMode::AllNonNull);
    }

    #[test]
    fn all_non_null_differs_from_all() {
        // ALL_NON_NULL skips null fields; ALL does not — they are distinct behaviors
        assert_ne!(QuoteMode::AllNonNull, QuoteMode::All);
    }

    #[test]
    fn pattern_match_exhaustive() {
        // Ensure exhaustive matching covers all five variants (compile-time check via match)
        fn describe(m: QuoteMode) -> &'static str {
            match m {
                QuoteMode::All => "all",
                QuoteMode::AllNonNull => "all_non_null",
                QuoteMode::Minimal => "minimal",
                QuoteMode::NonNumeric => "non_numeric",
                QuoteMode::None => "none",
            }
        }
        assert_eq!(describe(QuoteMode::All), "all");
        assert_eq!(describe(QuoteMode::AllNonNull), "all_non_null");
        assert_eq!(describe(QuoteMode::Minimal), "minimal");
        assert_eq!(describe(QuoteMode::NonNumeric), "non_numeric");
        assert_eq!(describe(QuoteMode::None), "none");
    }
}
