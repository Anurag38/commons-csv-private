/// Enumerates quoting behavior.
///
/// Mirrors `QuoteMode` from Apache Commons CSV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteMode {
    /// Quotes all fields.
    All,

    /// Quotes all non-null fields.
    AllNonNull,

    /// Quotes fields that contain special characters such as a field delimiter,
    /// quote character, or any of the characters in the line separator string.
    Minimal,

    /// Quotes all non-numeric fields.
    NonNumeric,

    /// Never quotes fields. When the delimiter occurs in data, the printer
    /// prefixes it with the escape character. If the escape character is not
    /// set, format validation throws an exception.
    None,
}

#[cfg(test)]
mod tests {
    use super::QuoteMode;

    // ── Basic derived-trait behaviour ────────────────────────────────────────

    #[test]
    fn clone_produces_equal_value() {
        let original = QuoteMode::All;
        let cloned = original.clone();
        assert_eq!(original, cloned);
    }

    #[test]
    fn copy_semantics_work() {
        let a = QuoteMode::Minimal;
        let b = a; // Copy, not move
        assert_eq!(a, b);
    }

    #[test]
    fn debug_format_is_non_empty() {
        for mode in all_variants() {
            let s = format!("{:?}", mode);
            assert!(!s.is_empty(), "Debug output should not be empty for {mode:?}");
        }
    }

    // ── Equality / inequality between every pair of variants ─────────────────

    #[test]
    fn each_variant_equals_itself() {
        for mode in all_variants() {
            assert_eq!(mode, mode, "{mode:?} should equal itself");
        }
    }

    #[test]
    fn distinct_variants_are_not_equal() {
        let variants = all_variants();
        for (i, a) in variants.iter().enumerate() {
            for (j, b) in variants.iter().enumerate() {
                if i != j {
                    assert_ne!(a, b, "{a:?} and {b:?} should not be equal");
                }
            }
        }
    }

    // ── Variant identity checks (parity with Java enum constants) ────────────

    #[test]
    fn all_variant_is_all() {
        let m = QuoteMode::All;
        assert!(matches!(m, QuoteMode::All));
        assert!(!matches!(m, QuoteMode::AllNonNull));
        assert!(!matches!(m, QuoteMode::Minimal));
        assert!(!matches!(m, QuoteMode::NonNumeric));
        assert!(!matches!(m, QuoteMode::None));
    }

    #[test]
    fn all_non_null_variant_is_all_non_null() {
        let m = QuoteMode::AllNonNull;
        assert!(matches!(m, QuoteMode::AllNonNull));
        assert!(!matches!(m, QuoteMode::All));
    }

    #[test]
    fn minimal_variant_is_minimal() {
        let m = QuoteMode::Minimal;
        assert!(matches!(m, QuoteMode::Minimal));
        assert!(!matches!(m, QuoteMode::All));
    }

    #[test]
    fn non_numeric_variant_is_non_numeric() {
        let m = QuoteMode::NonNumeric;
        assert!(matches!(m, QuoteMode::NonNumeric));
        assert!(!matches!(m, QuoteMode::All));
    }

    #[test]
    fn none_variant_is_none() {
        let m = QuoteMode::None;
        assert!(matches!(m, QuoteMode::None));
        assert!(!matches!(m, QuoteMode::All));
    }

    // ── Exhaustiveness: five variants total ──────────────────────────────────

    #[test]
    fn exactly_five_variants() {
        assert_eq!(all_variants().len(), 5);
    }

    /// Simulates a consumer that branches on every variant — ensures exhaustive
    /// match compiles without a wildcard arm.
    #[test]
    fn exhaustive_match_compiles_and_covers_all_variants() {
        for mode in all_variants() {
            let label = match mode {
                QuoteMode::All => "ALL",
                QuoteMode::AllNonNull => "ALL_NON_NULL",
                QuoteMode::Minimal => "MINIMAL",
                QuoteMode::NonNumeric => "NON_NUMERIC",
                QuoteMode::None => "NONE",
            };
            assert!(!label.is_empty());
        }
    }

    // ── Helper ───────────────────────────────────────────────────────────────

    fn all_variants() -> Vec<QuoteMode> {
        vec![
            QuoteMode::All,
            QuoteMode::AllNonNull,
            QuoteMode::Minimal,
            QuoteMode::NonNumeric,
            QuoteMode::None,
        ]
    }
}
