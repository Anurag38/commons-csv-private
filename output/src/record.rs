use std::collections::HashMap;
use std::sync::Arc;

/// A single CSV record.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    /// Field values.
    values: Vec<Option<String>>,
    /// Optional comment attached to this record.
    comment: Option<String>,
    /// Record number (1-based).
    record_number: u64,
    /// Character position in input where record started.
    character_position: u64,
    /// Optional shared header map: header name -> column index.
    header_map: Option<Arc<HashMap<String, usize>>>,
}

impl CsvRecord {
    pub fn new(
        values: Vec<Option<String>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
        header_map: Option<Arc<HashMap<String, usize>>>,
    ) -> Self {
        CsvRecord { values, comment, record_number, character_position, header_map }
    }

    /// Number of fields in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Get field value by index (returns the string or None if null).
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values.get(index).and_then(|v| v.as_deref())
    }

    /// Get field value by index as Option<Option<&str>> -- outer=present, inner=null.
    pub fn get_value(&self, index: usize) -> Option<Option<&str>> {
        self.values.get(index).map(|v| v.as_deref())
    }

    /// Get field by header name.
    pub fn get_by_name(&self, name: &str) -> Option<&str> {
        let map = self.header_map.as_ref()?;
        let idx = map.get(name)?;
        self.get(*idx)
    }

    /// Get the comment.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Get the record number (1-based).
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Get the character position where this record started.
    pub fn character_position(&self) -> u64 {
        self.character_position
    }

    /// Get field values as a slice.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }

    /// Iterator over field values.
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    /// Returns true if the number of values matches the number of headers (or no headers).
    pub fn is_consistent(&self, format: &crate::format::CsvFormat) -> bool {
        match &self.header_map {
            None => true,
            Some(map) => self.values.len() == map.len(),
        }
    }
}
