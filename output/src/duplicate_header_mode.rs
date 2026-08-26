/// Controls handling of duplicate header names — mirrors Java DuplicateHeaderMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DuplicateHeaderMode {
    /// Allow all duplicate headers. Java: ALLOW_ALL.
    AllowAll,
    /// Allow duplicate headers only if they are empty/blank strings. Java: ALLOW_EMPTY.
    AllowEmpty,
    /// Disallow duplicate headers entirely. Java: DISALLOW.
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
        assert_eq!(DuplicateHeaderMode::Disallow, DuplicateHeaderMode::Disallow);
        assert_ne!(DuplicateHeaderMode::AllowAll, DuplicateHeaderMode::Disallow);
    }

    #[test]
    fn test_copy() {
        let a = DuplicateHeaderMode::AllowEmpty;
        let b = a;
        assert_eq!(a, b);
    }
}
