use crate::CsvError;

#[derive(Debug, Clone, PartialEq)]
pub enum DuplicateHeaderMode {
    AllowAll,
    AllowEmpty,
    Disallow,
}

impl DuplicateHeaderMode {
    pub fn name(&self) -> &str {
        match self {
            DuplicateHeaderMode::AllowAll => "ALLOW_ALL",
            DuplicateHeaderMode::AllowEmpty => "ALLOW_EMPTY",
            DuplicateHeaderMode::Disallow => "DISALLOW",
        }
    }

    pub fn from_name(name: &str) -> Result<DuplicateHeaderMode, CsvError> {
        match name {
            "ALLOW_ALL" => Ok(DuplicateHeaderMode::AllowAll),
            "ALLOW_EMPTY" => Ok(DuplicateHeaderMode::AllowEmpty),
            "DISALLOW" => Ok(DuplicateHeaderMode::Disallow),
            _ => Err(CsvError::IllegalArgument(format!("Unknown DuplicateHeaderMode: {}", name))),
        }
    }
}
