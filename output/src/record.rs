use std::collections::HashMap;
use crate::error::CsvError;

/// A CSV record parsed from a CSV file.
#[derive(Debug, Clone)]
pub struct CSVRecord {
    pub(crate) values: Vec<Option<String>>,
    pub(crate) mapping: Option<HashMap<String, usize>>,
    pub(crate) comment: Option<String>,
    pub(crate) record_number: u64,
    pub(crate) character_position: u64,
}

impl CSVRecord {
    pub fn new(
        values: Vec<Option<String>>,
        mapping: Option<HashMap<String, usize>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
    ) -> Self {
        CSVRecord { values, mapping, comment, record_number, character_position }
    }

    /// Get value by index.
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values.get(index).and_then(|v| v.as_deref())
    }

    /// Get value by column name.
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvError> {
        unimplemented!()
    }

    /// Return the character position of this record in the source.
    pub fn get_character_position(&self) -> u64 { self.character_position }

    /// Return the comment for this record.
    pub fn get_comment(&self) -> Option<&str> { self.comment.as_deref() }

    /// Return the record number.
    pub fn get_record_number(&self) -> u64 { self.record_number }

    /// Return the number of values.
    pub fn size(&self) -> usize { self.values.len() }

    /// Whether the record size matches the header size.
    pub fn is_consistent(&self) -> bool {
        match &self.mapping {
            None => true,
            Some(m) => m.len() == self.values.len(),
        }
    }

    /// Whether a column name is mapped.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.mapping.as_ref().map_or(false, |m| m.contains_key(name))
    }

    /// Whether a column is mapped and has a value.
    pub fn is_set(&self, name: &str) -> bool {
        self.mapping.as_ref().and_then(|m| m.get(name)).map_or(false, |&i| i < self.values.len())
    }

    /// Whether this record has a comment.
    pub fn has_comment(&self) -> bool { self.comment.is_some() }

    /// Convert to a map.
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        unimplemented!()
    }

    /// Return values as a list.
    pub fn to_list(&self) -> Vec<Option<String>> {
        self.values.clone()
    }

    /// Return an iterator over raw string values.
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    /// Return a new record with value set by index.
    pub fn with_value_at(&self, index: usize, value: Option<String>) -> Self {
        unimplemented!()
    }

    /// Return a new record with value set by column name.
    pub fn with_value_named(&self, name: &str, value: Option<String>) -> Result<Self, CsvError> {
        unimplemented!()
    }

    /// Return a new record with a different comment.
    pub fn with_comment(&self, comment: Option<String>) -> Self {
        let mut r = self.clone();
        r.comment = comment;
        r
    }
}
