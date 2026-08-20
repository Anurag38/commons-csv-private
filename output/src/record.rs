use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use crate::error::CsvError;

/// A single CSV record (row), mirroring Java's `CSVRecord`.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    /// Field values for this record. A value is `None` when the format's null-string
    /// handling converts an empty/null-string field to a Rust `None`.
    pub(crate) values: Vec<Option<String>>,

    /// Shared reference to the parser's header name→index map, if any.
    pub(crate) header_map: Option<Rc<HashMap<String, usize>>>,

    /// 1-based record number as assigned by the parser.
    pub(crate) record_number: u64,

    /// Character position of the start of this record in the input stream.
    pub(crate) character_position: i64,

    /// Byte position of the start of this record in the input stream.
    pub(crate) byte_position: i64,

    /// Optional comment that precedes this record.
    pub(crate) comment: Option<String>,
}

impl CsvRecord {
    /// Creates a new `CsvRecord`.
    pub fn new(
        values: Vec<Option<String>>,
        header_map: Option<Rc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: u64,
        character_position: i64,
        byte_position: i64,
    ) -> Self {
        CsvRecord {
            values,
            header_map,
            comment,
            record_number,
            character_position,
            byte_position,
        }
    }

    // ---- indexed access ----

    /// Returns the value at the given 0-based column index.
    ///
    /// Panics (like Java's `ArrayIndexOutOfBoundsException`) when `index` is out of range.
    pub fn get(&self, index: usize) -> Option<&str> {
        match self.values.get(index) {
            Some(v) => v.as_deref(),
            None => panic!(
                "Index {} is out of bounds for record with {} values",
                index,
                self.values.len()
            ),
        }
    }

    /// Returns the value for the given column name.
    ///
    /// Errors:
    /// - `HeaderMappingNotFound` if no header map was provided.
    /// - `Message` if the name is not in the header map.
    /// - `Message` if the mapped index is out of range.
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvError> {
        let header_map = self.header_map.as_ref().ok_or_else(|| {
            CsvError::HeaderMappingNotFound(
                "No header mapping was specified, the record values can't be accessed by name"
                    .to_string(),
            )
        })?;
        let index = header_map.get(name).ok_or_else(|| {
            let keys: Vec<&str> = header_map.keys().map(|s| s.as_str()).collect();
            CsvError::Message(format!(
                "Mapping for {} not found, expected one of {:?}",
                name, keys
            ))
        })?;
        let idx = *index;
        if idx >= self.values.len() {
            return Err(CsvError::Message(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                idx,
                self.values.len()
            )));
        }
        Ok(self.values[idx].as_deref())
    }

    // ---- position accessors ----

    /// Returns the 1-based record number.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the 1-based record number (alias).
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the character position of the start of this record.
    pub fn get_character_position(&self) -> i64 {
        self.character_position
    }

    /// Returns the byte position of the start of this record.
    pub fn get_byte_position(&self) -> i64 {
        self.byte_position
    }

    // ---- comment accessors ----

    /// Returns the comment for this record, if any.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns `true` if this record has an associated comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    // ---- size / consistency ----

    /// Returns the number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns the number of values in this record (alias).
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns `true` if there are no values.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Returns `true` when the record size matches the header size (or no header was set).
    pub fn is_consistent(&self) -> bool {
        match &self.header_map {
            None => true,
            Some(hm) => hm.len() == self.values.len(),
        }
    }

    // ---- mapped / set checks ----

    /// Returns `true` if the given column name is in the header map.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.header_map
            .as_ref()
            .map(|hm| hm.contains_key(name))
            .unwrap_or(false)
    }

    /// Returns `true` if the given column index is valid.
    pub fn is_set_by_index(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Returns `true` if the given column name is mapped AND has a valid index.
    pub fn is_set_by_name(&self, name: &str) -> bool {
        match &self.header_map {
            None => false,
            Some(hm) => match hm.get(name) {
                None => false,
                Some(&idx) => idx < self.values.len(),
            },
        }
    }

    // ---- conversion ----

    /// Returns a new `Vec<Option<String>>` with copies of all values.
    pub fn to_list(&self) -> Vec<Option<String>> {
        self.values.clone()
    }

    /// Returns an iterator over the values (yielding `Option<&str>`).
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    /// Converts this record into an insertion-order map of header name → value.
    ///
    /// Last-wins semantics for duplicate header names (inherits from how the
    /// header map is built by the parser – each duplicate overwrites the
    /// earlier entry, so the final index is the last-seen one).
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let mut map = HashMap::new();
        if let Some(hm) = &self.header_map {
            for (key, &idx) in hm.iter() {
                if idx < self.values.len() {
                    map.insert(key.clone(), self.values[idx].clone());
                }
            }
        }
        map
    }

    /// Puts all values of this record into the given mutable map.
    pub fn put_in<'a>(
        &'a self,
        map: &'a mut HashMap<String, Option<String>>,
    ) -> &'a mut HashMap<String, Option<String>> {
        if let Some(hm) = &self.header_map {
            for (key, &idx) in hm.iter() {
                if idx < self.values.len() {
                    map.insert(key.clone(), self.values[idx].clone());
                }
            }
        }
        map
    }

    /// Borrows the internal values slice.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }
}

impl fmt::Display for CsvRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Mirror Java: CSVRecord [comment='...', recordNumber=N, values=[...]]
        write!(
            f,
            "CSVRecord [comment='{}', recordNumber={}, values={:?}]",
            self.comment.as_deref().unwrap_or(""),
            self.record_number,
            self.values,
        )
    }
}
