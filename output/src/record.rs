use std::collections::HashMap;

/// A single CSV record (row), mirroring Java's `CSVRecord`.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    pub(crate) values: Vec<Option<String>>,
    pub(crate) header_map: Option<HashMap<String, usize>>,
    pub(crate) record_number: u64,
    pub(crate) character_position: u64,
    pub(crate) comment: Option<String>,
}

impl CsvRecord {
    /// Returns the value at the given column index.
    pub fn get(&self, index: usize) -> Option<&str> {
        todo!()
    }

    /// Returns the value for the given column name.
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, crate::error::CsvError> {
        todo!()
    }

    /// Returns the 1-based record number.
    pub fn record_number(&self) -> u64 {
        todo!()
    }

    /// Returns the number of values in this record.
    pub fn len(&self) -> usize {
        todo!()
    }

    /// Returns `true` if there are no values.
    pub fn is_empty(&self) -> bool {
        todo!()
    }
}
