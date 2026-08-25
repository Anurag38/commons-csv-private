use std::collections::HashMap;

use crate::error::{CsvError, Result};

/// Ordered header map: preserves insertion order, last-duplicate-wins semantics
/// are enforced at construction time (caller provides the map already deduped).
/// We store entries in insertion order for to_map() iteration.
#[derive(Debug, Clone)]
pub struct HeaderMap {
    /// Insertion-ordered list of (name, index) pairs.
    entries: Vec<(String, usize)>,
    /// Fast lookup: name -> index into values (same as entries value).
    lookup: HashMap<String, usize>,
}

impl HeaderMap {
    /// Build from an insertion-ordered list; last duplicate wins.
    pub fn from_entries(pairs: Vec<(String, usize)>) -> Self {
        let mut lookup: HashMap<String, usize> = HashMap::new();
        let mut entries: Vec<(String, usize)> = Vec::new();
        for (name, idx) in pairs {
            lookup.insert(name.clone(), idx);
            // Update or insert in-order list
            if let Some(pos) = entries.iter().position(|(n, _)| n == &name) {
                entries[pos].1 = idx;
            } else {
                entries.push((name, idx));
            }
        }
        HeaderMap { entries, lookup }
    }

    pub fn get(&self, name: &str) -> Option<usize> {
        self.lookup.get(name).copied()
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.lookup.contains_key(name)
    }

    pub fn len(&self) -> usize {
        self.lookup.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, usize)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), *v))
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(k, _)| k.as_str())
    }
}

/// A single CSV record, analogous to Java's CSVRecord.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    values: Vec<String>,
    /// Header name -> column index mapping (insertion order preserved).
    /// None means no header was specified.
    mapping: Option<HeaderMap>,
    comment: Option<String>,
    record_number: i64,
    character_position: i64,
    byte_position: i64,
}

impl CsvRecord {
    /// Create a new CsvRecord.
    pub fn new(
        values: Vec<String>,
        mapping: Option<HeaderMap>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
        byte_position: i64,
    ) -> Self {
        CsvRecord { values, mapping, comment, record_number, character_position, byte_position }
    }

    /// Build from raw ordered pairs (convenience constructor).
    pub fn with_header_pairs(
        values: Vec<String>,
        header_pairs: Option<Vec<(String, usize)>>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
        byte_position: i64,
    ) -> Self {
        let mapping = header_pairs.map(HeaderMap::from_entries);
        CsvRecord { values, mapping, comment, record_number, character_position, byte_position }
    }

    /// Get the value at the given 0-based index. Panics on out-of-bounds (mirrors Java array access).
    pub fn get(&self, index: usize) -> &str {
        &self.values[index]
    }

    /// Get the value by header name.
    ///
    /// # Errors
    /// - `CsvError` (IllegalState) if no header mapping was provided.
    /// - `CsvError` (IllegalArgument) if the name is not mapped or the record is inconsistent.
    pub fn get_by_name(&self, name: &str) -> Result<&str> {
        let mapping = self.mapping.as_ref().ok_or_else(|| {
            CsvError::new(
                "No header mapping was specified, the record values can't be accessed by name",
            )
        })?;
        let index = mapping.get(name).ok_or_else(|| {
            let keys: Vec<&str> = mapping.keys().collect();
            CsvError::new(format!(
                "Mapping for {} not found, expected one of {:?}",
                name, keys
            ))
        })?;
        if index >= self.values.len() {
            return Err(CsvError::new(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                index,
                self.values.len()
            )));
        }
        Ok(&self.values[index])
    }

    /// Return the comment associated with this record, if any.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Return the record number.
    pub fn get_record_number(&self) -> i64 {
        self.record_number
    }

    /// Return the character position at start of this record.
    pub fn get_character_position(&self) -> i64 {
        self.character_position
    }

    /// Return the byte position at start of this record.
    pub fn get_byte_position(&self) -> i64 {
        self.byte_position
    }

    /// Return the number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Return true if this record has the same number of fields as the header (or no header).
    pub fn is_consistent(&self) -> bool {
        match &self.mapping {
            None => true,
            Some(m) => m.len() == self.values.len(),
        }
    }

    /// Return true if the given header name is mapped.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.mapping.as_ref().map_or(false, |m| m.contains_key(name))
    }

    /// Return true if the given index is within bounds.
    pub fn is_set(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Return true if the given name maps to a valid (in-bounds) value.
    pub fn is_set_by_name(&self, name: &str) -> bool {
        match &self.mapping {
            None => false,
            Some(m) => match m.get(name) {
                None => false,
                Some(idx) => idx < self.values.len(),
            },
        }
    }

    /// Return true if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Return the raw values slice.
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Convert to an ordered map of header→value (insertion order; last duplicate wins).
    /// Returns empty map if no header mapping exists.
    pub fn to_map(&self) -> Vec<(String, String)> {
        let mut result = Vec::new();
        self.put_in_vec(&mut result);
        result
    }

    /// Put all header→value pairs into the given ordered vec (insertion order).
    pub fn put_in_vec(&self, map: &mut Vec<(String, String)>) {
        if let Some(m) = &self.mapping {
            for (key, idx) in m.iter() {
                if idx < self.values.len() {
                    map.push((key.to_string(), self.values[idx].clone()));
                }
            }
        }
    }

    /// Put all header→value pairs into the given HashMap.
    pub fn put_in(&self, map: &mut HashMap<String, String>) {
        if let Some(m) = &self.mapping {
            for (key, idx) in m.iter() {
                if idx < self.values.len() {
                    map.insert(key.to_string(), self.values[idx].clone());
                }
            }
        }
    }

    /// Convert to a Vec of values (clone).
    pub fn to_list(&self) -> Vec<String> {
        self.values.clone()
    }

    /// Return an iterator over the values.
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.values.iter()
    }
}

impl IntoIterator for CsvRecord {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;
    fn into_iter(self) -> Self::IntoIter {
        self.values.into_iter()
    }
}

impl<'a> IntoIterator for &'a CsvRecord {
    type Item = &'a String;
    type IntoIter = std::slice::Iter<'a, String>;
    fn into_iter(self) -> Self::IntoIter {
        self.values.iter()
    }
}

impl std::fmt::Display for CsvRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "CSVRecord [comment='{:?}', recordNumber={}, values={:?}]",
            self.comment, self.record_number, self.values
        )
    }
}
