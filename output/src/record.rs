use std::collections::HashMap;
use std::sync::Arc;

use crate::error::{CsvError, CsvResult};

/// A parsed CSV record. Mirrors Java's CSVRecord.
#[derive(Debug, Clone)]
pub struct CSVRecord {
    pub(crate) values: Vec<Option<String>>,
    pub(crate) comment: Option<String>,
    pub(crate) record_number: u64,
    pub(crate) character_position: u64,
    pub(crate) byte_position: u64,
    pub(crate) header_map: Option<Arc<HashMap<String, usize>>>,
    pub(crate) header_names: Option<Arc<Vec<String>>>,
}

impl CSVRecord {
    /// Returns the value at the given column index (None if null, or index OOB).
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values.get(index).and_then(|v| v.as_deref())
    }

    /// Returns the value for the named column.
    /// Mirrors Java: throws IllegalStateException if no header, IllegalArgumentException if not mapped or inconsistent.
    pub fn get_by_name(&self, name: &str) -> CsvResult<Option<&str>> {
        let header_map = self.header_map.as_ref().ok_or_else(|| {
            CsvError::IllegalState(
                "No header mapping was specified, the record values can't be accessed by name"
                    .to_string(),
            )
        })?;
        let index = header_map.get(name).ok_or_else(|| {
            let keys: Vec<&str> = header_map.keys().map(|s| s.as_str()).collect();
            CsvError::IllegalArgument(format!(
                "Mapping for {} not found, expected one of {:?}",
                name, keys
            ))
        })?;
        self.values.get(*index).map(|v| v.as_deref()).ok_or_else(|| {
            CsvError::IllegalArgument(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                index,
                self.values.len()
            ))
        })
    }

    /// Returns the byte position of the start of this record in the input.
    pub fn get_byte_position(&self) -> u64 {
        self.byte_position
    }

    /// Returns the character position of the start of this record.
    pub fn get_character_position(&self) -> u64 {
        self.character_position
    }

    /// Returns the comment associated with this record, if any.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns the record number (1-based).
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns true if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Returns true if the record is consistent (same number of fields as header).
    pub fn is_consistent(&self) -> bool {
        match &self.header_map {
            None => true,
            Some(hm) => self.values.len() == hm.len(),
        }
    }

    /// Returns true if the named column is mapped in the header.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.header_map
            .as_ref()
            .map(|hm| hm.contains_key(name))
            .unwrap_or(false)
    }

    /// Returns true if the column at the given index has a value (index in range).
    pub fn is_set_index(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Returns true if the named column has a value (mapped and in range).
    pub fn is_set_name(&self, name: &str) -> bool {
        match &self.header_map {
            None => false,
            Some(hm) => {
                if let Some(&idx) = hm.get(name) {
                    idx < self.values.len()
                } else {
                    false
                }
            }
        }
    }

    /// Returns the number of values (fields) in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns a slice of all values in this record.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }

    /// Returns an iterator over the string values (None → None for null).
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    /// Converts this record's values to a map using the header.
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let mut map = HashMap::new();
        if let Some(ref header_names) = self.header_names {
            for (i, name) in header_names.iter().enumerate() {
                let val = self.values.get(i).cloned().flatten();
                map.insert(name.clone(), val);
            }
        }
        map
    }
}
