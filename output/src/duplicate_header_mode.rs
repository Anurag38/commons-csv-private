/// Defines how duplicate column headers are handled (ported from DuplicateHeaderMode.java).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DuplicateHeaderMode {
    /// Allow all duplicates (no validation).
    ALLOW_ALL,
    /// Allow empty/blank duplicate headers but reject non-empty duplicates.
    ALLOW_EMPTY,
    /// Disallow all duplicates; throws an error on duplicate header names.
    DISALLOW,
}
