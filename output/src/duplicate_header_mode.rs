/// Enumerates how duplicate header fields should be handled (mirrors DuplicateHeaderMode.java).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum DuplicateHeaderMode {
    /// Allows all duplicate headers.
    AllowAll,
    /// Allows duplicate headers only if they're empty, blank, or null strings.
    AllowEmpty,
    /// Disallows duplicate headers entirely.
    Disallow,
}
