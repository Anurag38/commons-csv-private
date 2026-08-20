/// Enumerates how duplicate header fields should be handled.
///
/// Maps to Java's `DuplicateHeaderMode` enum in Apache Commons CSV (since 1.10.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateHeaderMode {
    /// Allows all duplicate headers.
    AllowAll,

    /// Allows duplicate headers only if they are empty, blank, or null strings.
    AllowEmpty,

    /// Disallows duplicate headers entirely.
    Disallow,
}
