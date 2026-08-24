use std::collections::HashMap;
use std::rc::Rc;

/// A CSV record returned by the parser. Analog of Java's CSVRecord.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    /// Field values (None represents a null/missing value).
    values: Vec<Option<String>>,
    /// Shared header-name-to-index mapping.
    header_map: Option<Rc<HashMap<String, usize>>>,
    /// Comment for this record, if any.
    comment: Option<String>,
    /// 1-based record number.
    record_number: u64,
    /// Character offset of this record in the stream.
    character_position: u64,
}

impl CsvRecord {
    /// Creates a new CsvRecord.
    pub fn new(
        values: Vec<Option<String>>,
        header_map: Option<Rc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
    ) -> Self {
        CsvRecord {
            values,
            header_map,
            comment,
            record_number,
            character_position,
        }
    }

    /// Returns the value at the given column index, or None if out of bounds / null.
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values.get(index).and_then(|v| v.as_deref())
    }

    /// Returns the value for the given column name, or None if not found.
    pub fn get_by_name(&self, name: &str) -> Option<&str> {
        self.header_map.as_ref()
            .and_then(|m| m.get(name))
            .and_then(|&i| self.values.get(i).and_then(|v| v.as_deref()))
    }

    /// Returns the number of fields in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns true if the record has the given number of values matching the header.
    pub fn is_consistent(&self) -> bool {
        self.header_map.as_ref().map_or(true, |m| self.values.len() == m.len())
    }

    /// Returns true if this record contains a mapping for the given header name.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.header_map.as_ref().map_or(false, |m| m.contains_key(name))
    }

    /// Returns true if the value at `index` is set (non-null).
    pub fn is_set(&self, index: usize) -> bool {
        self.values.get(index).map_or(false, |v| v.is_some())
    }

    /// Returns true if the named value is set.
    pub fn is_set_by_name(&self, name: &str) -> bool {
        self.header_map.as_ref()
            .and_then(|m| m.get(name))
            .map_or(false, |&i| self.values.get(i).map_or(false, |v| v.is_some()))
    }

    /// Returns the raw values of this record.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }

    /// Returns the header map.
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_deref()
    }

    /// Returns the comment for this record, if any.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns the 1-based record number.
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the character offset of this record.
    pub fn character_position(&self) -> u64 {
        self.character_position
    }

    /// Returns an iterator over all field values.
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    /// Converts this record to a map of header name → value.
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let hm = match &self.header_map {
            Some(h) => h,
            None => return HashMap::new(),
        };
        hm.iter().map(|(k, &i)| (k.clone(), self.values.get(i).cloned().flatten())).collect()
    }

    /// Returns values as a plain Vec<String> (nulls become empty strings).
    pub fn to_string_vec(&self) -> Vec<String> {
        self.values.iter().map(|v| v.clone().unwrap_or_default()).collect()
    }
}
