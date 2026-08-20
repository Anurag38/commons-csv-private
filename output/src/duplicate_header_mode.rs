/// Enumerates how duplicate header fields should be handled (port of DuplicateHeaderMode.java).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateHeaderMode {
    /// Allows all duplicate headers.
    AllowAll,
    /// Allows duplicate headers only if they're empty, blank, or null strings.
    AllowEmpty,
    /// Disallows duplicate headers entirely.
    Disallow,
}
