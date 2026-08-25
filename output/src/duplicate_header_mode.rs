/// Enumerates how duplicate header fields should be handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DuplicateHeaderMode {
    /// Allows all duplicate headers.
    AllowAll,
    /// Allows duplicate headers only if they are empty, blank, or null strings.
    AllowEmpty,
    /// Disallows duplicate headers entirely.
    Disallow,
}
