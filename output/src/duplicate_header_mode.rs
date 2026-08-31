use serde::{Deserialize, Serialize};

/// Enumerates how duplicate header fields should be handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DuplicateHeaderMode {
    /// Allows all duplicate headers.
    AllowAll,
    /// Allows duplicate headers only if they are empty, blank, or null strings.
    AllowEmpty,
    /// Disallows duplicate headers entirely.
    Disallow,
}

impl std::fmt::Display for DuplicateHeaderMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            DuplicateHeaderMode::AllowAll => "ALLOW_ALL",
            DuplicateHeaderMode::AllowEmpty => "ALLOW_EMPTY",
            DuplicateHeaderMode::Disallow => "DISALLOW",
        };
        f.write_str(s)
    }
}

impl std::str::FromStr for DuplicateHeaderMode {
    type Err = crate::error::CsvError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "ALLOW_ALL" => Ok(DuplicateHeaderMode::AllowAll),
            "ALLOW_EMPTY" => Ok(DuplicateHeaderMode::AllowEmpty),
            "DISALLOW" => Ok(DuplicateHeaderMode::Disallow),
            _ => Err(crate::error::CsvError::InvalidInput(format!("Unknown DuplicateHeaderMode: {s}"))),
        }
    }
}
