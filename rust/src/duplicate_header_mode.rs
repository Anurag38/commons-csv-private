/// Controls how duplicate header fields are handled when parsing CSV with headers.
///
/// Ports `DuplicateHeaderMode` from Apache Commons CSV (Java) to Rust.
/// Used when a header row is present and two or more columns share the same name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DuplicateHeaderMode {
    /// Allows all duplicate headers.
    AllowAll,

    /// Allows duplicate headers only if they are empty or blank strings.
    AllowEmpty,

    /// Disallows duplicate headers entirely.
    Disallow,
}

#[cfg(test)]
mod tests {
    use super::DuplicateHeaderMode;

    // Helper: simulate the logic a CSV parser would apply when checking a header list.
    fn validate_headers(headers: &[&str], mode: DuplicateHeaderMode) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for &h in headers {
            let is_blank = h.trim().is_empty();
            if !seen.insert(h) {
                // duplicate detected
                match mode {
                    DuplicateHeaderMode::AllowAll => {
                        // always ok
                    }
                    DuplicateHeaderMode::AllowEmpty => {
                        if !is_blank {
                            return Err(format!("Duplicate non-empty header: {:?}", h));
                        }
                    }
                    DuplicateHeaderMode::Disallow => {
                        return Err(format!("Duplicate header not allowed: {:?}", h));
                    }
                }
            }
        }
        Ok(())
    }

    // --- AllowAll ---

    #[test]
    fn allow_all_accepts_unique_headers() {
        assert!(validate_headers(&["a", "b", "c"], DuplicateHeaderMode::AllowAll).is_ok());
    }

    #[test]
    fn allow_all_accepts_duplicate_non_empty() {
        assert!(validate_headers(&["a", "a", "b"], DuplicateHeaderMode::AllowAll).is_ok());
    }

    #[test]
    fn allow_all_accepts_duplicate_empty() {
        assert!(validate_headers(&["", "", "b"], DuplicateHeaderMode::AllowAll).is_ok());
    }

    #[test]
    fn allow_all_accepts_all_same() {
        assert!(validate_headers(&["x", "x", "x"], DuplicateHeaderMode::AllowAll).is_ok());
    }

    // --- AllowEmpty ---

    #[test]
    fn allow_empty_accepts_unique_headers() {
        assert!(validate_headers(&["a", "b", "c"], DuplicateHeaderMode::AllowEmpty).is_ok());
    }

    #[test]
    fn allow_empty_accepts_duplicate_empty_string() {
        assert!(validate_headers(&["", "", "b"], DuplicateHeaderMode::AllowEmpty).is_ok());
    }

    #[test]
    fn allow_empty_accepts_duplicate_blank_whitespace() {
        assert!(validate_headers(&[" ", " ", "b"], DuplicateHeaderMode::AllowEmpty).is_ok());
    }

    #[test]
    fn allow_empty_rejects_duplicate_non_empty() {
        let result = validate_headers(&["a", "a", "b"], DuplicateHeaderMode::AllowEmpty);
        assert!(result.is_err(), "expected error for duplicate non-empty header");
        assert!(result.unwrap_err().contains("a"));
    }

    #[test]
    fn allow_empty_rejects_mixed_empty_and_non_empty_duplicates() {
        // The empty duplicate is fine; the non-empty one should fail.
        let result = validate_headers(&["a", "b", "b", "", ""], DuplicateHeaderMode::AllowEmpty);
        assert!(result.is_err());
    }

    // --- Disallow ---

    #[test]
    fn disallow_accepts_unique_headers() {
        assert!(validate_headers(&["a", "b", "c"], DuplicateHeaderMode::Disallow).is_ok());
    }

    #[test]
    fn disallow_rejects_duplicate_non_empty() {
        let result = validate_headers(&["a", "a"], DuplicateHeaderMode::Disallow);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("a"));
    }

    #[test]
    fn disallow_rejects_duplicate_empty() {
        let result = validate_headers(&["", ""], DuplicateHeaderMode::Disallow);
        assert!(result.is_err());
    }

    #[test]
    fn disallow_rejects_duplicate_blank() {
        let result = validate_headers(&[" ", " "], DuplicateHeaderMode::Disallow);
        assert!(result.is_err());
    }

    // --- Variant identity and trait behaviour ---

    #[test]
    fn variants_are_distinct() {
        assert_ne!(DuplicateHeaderMode::AllowAll, DuplicateHeaderMode::AllowEmpty);
        assert_ne!(DuplicateHeaderMode::AllowAll, DuplicateHeaderMode::Disallow);
        assert_ne!(DuplicateHeaderMode::AllowEmpty, DuplicateHeaderMode::Disallow);
    }

    #[test]
    fn variants_are_copy_and_eq() {
        let mode = DuplicateHeaderMode::AllowAll;
        let copy = mode;
        assert_eq!(mode, copy);
    }

    #[test]
    fn debug_output_is_non_empty() {
        assert!(!format!("{:?}", DuplicateHeaderMode::AllowAll).is_empty());
        assert!(!format!("{:?}", DuplicateHeaderMode::AllowEmpty).is_empty());
        assert!(!format!("{:?}", DuplicateHeaderMode::Disallow).is_empty());
    }
}
