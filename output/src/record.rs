use std::collections::HashMap;

/// A single CSV record, analogous to Java's CSVRecord.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    values: Vec<String>,
    mapping: Option<HashMap<String, usize>>,
    comment: Option<String>,
    record_number: u64,
    character_position: u64,
}

impl CsvRecord {
    /// Create a new CsvRecord.
    pub fn new(
        values: Vec<String>,
        mapping: Option<HashMap<String, usize>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
    ) -> Self {
        CsvRecord { values, mapping, comment, record_number, character_position }
    }

    /// Get the value at the given 0-based index.
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values.get(index).map(String::as_str)
    }

    /// Get the value by header name.
    pub fn get_by_name(&self, name: &str) -> Option<&str> {
        unimplemented!()
    }

    /// Return the comment associated with this record, if any.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Return the 1-based record number.
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Return the character position at start of this record.
    pub fn character_position(&self) -> u64 {
        self.character_position
    }

    /// Return the number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Return true if this record has the same number of fields as the header.
    pub fn is_consistent(&self) -> bool {
        unimplemented!()
    }

    /// Return true if the given header name is mapped.
    pub fn is_mapped(&self, name: &str) -> bool {
        unimplemented!()
    }

    /// Return true if the given index is within bounds.
    pub fn is_set_index(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Return true if the given name maps to a valid value.
    pub fn is_set_name(&self, name: &str) -> bool {
        unimplemented!()
    }

    /// Return true if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Return the raw values slice.
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Convert to a HashMap of header→value.
    pub fn to_map(&self) -> HashMap<String, String> {
        unimplemented!()
    }

    /// Return an iterator over the values.
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.values.iter()
    }
}

impl std::fmt::Display for CsvRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.values)
    }
}
