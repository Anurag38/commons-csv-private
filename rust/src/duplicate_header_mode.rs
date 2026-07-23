/// Enumerates how duplicate header fields should be handled.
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
    use super::*;

    #[test]
    fn test_all_variants_exist() {
        let _ = DuplicateHeaderMode::AllowAll;
        let _ = DuplicateHeaderMode::AllowEmpty;
        let _ = DuplicateHeaderMode::Disallow;
    }

    #[test]
    fn test_equality() {
        assert_eq!(DuplicateHeaderMode::AllowAll, DuplicateHeaderMode::AllowAll);
        assert_eq!(DuplicateHeaderMode::AllowEmpty, DuplicateHeaderMode::AllowEmpty);
        assert_eq!(DuplicateHeaderMode::Disallow, DuplicateHeaderMode::Disallow);
        assert_ne!(DuplicateHeaderMode::AllowAll, DuplicateHeaderMode::Disallow);
    }

    #[test]
    fn test_clone_copy() {
        let a = DuplicateHeaderMode::AllowAll;
        let b = a;
        let c = a.clone();
        assert_eq!(a, b);
        assert_eq!(a, c);
    }

    #[test]
    fn test_debug() {
        assert_eq!(format!("{:?}", DuplicateHeaderMode::AllowAll), "AllowAll");
        assert_eq!(format!("{:?}", DuplicateHeaderMode::AllowEmpty), "AllowEmpty");
        assert_eq!(format!("{:?}", DuplicateHeaderMode::Disallow), "Disallow");
    }
}
