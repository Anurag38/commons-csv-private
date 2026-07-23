/// Enumerates how duplicate header fields should be handled
/// if the header is not null.
///
/// Ported from Java: org.apache.commons.csv.DuplicateHeaderMode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateHeaderMode {
    /// Allows all duplicate headers.
    AllowAll,

    /// Allows duplicate headers only if they're empty, blank, or null strings.
    AllowEmpty,

    /// Disallows duplicate headers entirely.
    Disallow,
}

#[cfg(test)]
mod tests {
    use super::DuplicateHeaderMode;

    #[test]
    fn test_variants_are_distinct() {
        assert_ne!(DuplicateHeaderMode::AllowAll, DuplicateHeaderMode::AllowEmpty);
        assert_ne!(DuplicateHeaderMode::AllowAll, DuplicateHeaderMode::Disallow);
        assert_ne!(DuplicateHeaderMode::AllowEmpty, DuplicateHeaderMode::Disallow);
    }

    #[test]
    fn test_clone_and_copy() {
        let mode = DuplicateHeaderMode::AllowAll;
        let cloned = mode.clone();
        let copied = mode;
        assert_eq!(mode, cloned);
        assert_eq!(mode, copied);
    }

    #[test]
    fn test_debug_format() {
        assert_eq!(format!("{:?}", DuplicateHeaderMode::AllowAll), "AllowAll");
        assert_eq!(format!("{:?}", DuplicateHeaderMode::AllowEmpty), "AllowEmpty");
        assert_eq!(format!("{:?}", DuplicateHeaderMode::Disallow), "Disallow");
    }

    #[test]
    fn test_equality() {
        assert_eq!(DuplicateHeaderMode::AllowAll, DuplicateHeaderMode::AllowAll);
        assert_eq!(DuplicateHeaderMode::AllowEmpty, DuplicateHeaderMode::AllowEmpty);
        assert_eq!(DuplicateHeaderMode::Disallow, DuplicateHeaderMode::Disallow);
    }

    #[test]
    fn test_allow_all_semantics() {
        // AllowAll should permit any duplicate header, including non-empty ones
        let mode = DuplicateHeaderMode::AllowAll;
        // Simulate the behavioral check: AllowAll accepts any header name
        let allows_nonempty_dup = matches!(mode, DuplicateHeaderMode::AllowAll);
        assert!(allows_nonempty_dup);
    }

    #[test]
    fn test_allow_empty_semantics() {
        // AllowEmpty only permits duplicates when the header is empty/blank
        let mode = DuplicateHeaderMode::AllowEmpty;
        let allows_empty_dup = matches!(mode, DuplicateHeaderMode::AllowAll | DuplicateHeaderMode::AllowEmpty);
        let disallows_nonempty_dup = !matches!(mode, DuplicateHeaderMode::AllowAll);
        assert!(allows_empty_dup);
        assert!(disallows_nonempty_dup);
    }

    #[test]
    fn test_disallow_semantics() {
        // Disallow rejects all duplicates regardless of content
        let mode = DuplicateHeaderMode::Disallow;
        let allows_any_dup = matches!(mode, DuplicateHeaderMode::AllowAll | DuplicateHeaderMode::AllowEmpty);
        assert!(!allows_any_dup);
    }
}
