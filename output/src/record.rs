use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use indexmap::IndexMap;
use crate::error::CsvError;

/// Shared header information: name→last-occurrence-index map plus declaration order.
/// Constructed by the parser and shared (via Rc) across all records it produces.
#[derive(Debug, Clone)]
pub struct Headers {
    /// Maps header name to the LAST column index (for duplicate header support).
    pub map: HashMap<String, usize>,
    /// Header names in declaration order (may contain duplicates).
    pub names: Vec<String>,
}

impl Headers {
    pub fn new(map: HashMap<String, usize>, names: Vec<String>) -> Self {
        Headers { map, names }
    }
}

/// A single CSV record (mirrors CSVRecord.java).
#[derive(Debug, Clone)]
pub struct CsvRecord {
    /// Field values; None represents a null field, Some("") an empty field.
    pub(crate) values: Vec<Option<String>>,
    /// Optional comment attached to this record.
    pub(crate) comment: Option<String>,
    /// 1-based record number within the file.
    pub(crate) record_number: u64,
    /// Character offset of the start of this record in the input.
    pub(crate) character_position: u64,
    /// Byte offset of the start of this record in the input (0 if not tracked).
    pub(crate) byte_position: u64,
    /// Shared header information (from parser), or None if no headers.
    pub(crate) headers: Option<Rc<Headers>>,
}

impl CsvRecord {
    /// Create a new CsvRecord.
    pub fn new(
        values: Vec<Option<String>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
        byte_position: u64,
        headers: Option<Rc<Headers>>,
    ) -> Self {
        CsvRecord {
            values,
            comment,
            record_number,
            character_position,
            byte_position,
            headers,
        }
    }

    /// Returns the value at the given column index (0-based). Returns None if index is out of bounds.
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values.get(index).and_then(|v| v.as_deref())
    }

    /// Returns the value for the named column.
    ///
    /// # Errors
    /// - `InvalidConfig` if no header map was provided (IllegalState equivalent).
    /// - `InvalidFormat` if the name is not mapped or the record is inconsistent (IllegalArgument equivalent).
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvError> {
        let headers = self.headers.as_ref().ok_or_else(|| {
            CsvError::InvalidConfig(
                "No header mapping was specified, the record values can't be accessed by name"
                    .to_string(),
            )
        })?;
        let &index = headers.map.get(name).ok_or_else(|| {
            let keys: Vec<&str> = headers.map.keys().map(|s| s.as_str()).collect();
            CsvError::InvalidFormat(format!(
                "Mapping for {} not found, expected one of {:?}",
                name, keys
            ))
        })?;
        if index >= self.values.len() {
            return Err(CsvError::InvalidFormat(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                index,
                self.values.len()
            )));
        }
        Ok(self.values[index].as_deref())
    }

    /// Returns the value for a column identified by an enum variant name.
    pub fn get_by_enum(&self, enum_name: &str) -> Result<Option<&str>, CsvError> {
        self.get_by_name(enum_name)
    }

    /// Returns the comment attached to this record (if any).
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns true if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Returns the 1-based record number.
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the character position of the start of this record.
    pub fn character_position(&self) -> u64 {
        self.character_position
    }

    /// Returns the byte position of the start of this record (0 if not tracked).
    pub fn byte_position(&self) -> u64 {
        self.byte_position
    }

    /// Returns the number of fields in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns true if the number of fields matches the header count (or no header).
    pub fn is_consistent(&self) -> bool {
        match &self.headers {
            None => true,
            Some(h) => h.map.len() == self.values.len(),
        }
    }

    /// Returns true if the named column is mapped in the header.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.headers
            .as_ref()
            .map(|h| h.map.contains_key(name))
            .unwrap_or(false)
    }

    /// Returns true if the field at `index` is within bounds.
    pub fn is_set(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Returns true if the named column is mapped and its index is within bounds.
    pub fn is_set_by_name(&self, name: &str) -> bool {
        if let Some(h) = &self.headers {
            if let Some(&idx) = h.map.get(name) {
                return idx < self.values.len();
            }
        }
        false
    }

    /// Returns an iterator over the (possibly null) field values.
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    /// Returns the fields as a slice of `Option<String>`.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }

    /// Returns a list of the field values.
    pub fn to_list(&self) -> Vec<Option<String>> {
        self.values.clone()
    }

    /// Puts all values of this record into the given map (column name → value).
    /// Iterates headers in declaration order; last-occurrence semantics are encoded
    /// in the header map (duplicate names point to the last index).
    /// If the headers are None, the map is returned unchanged.
    pub fn put_in<'a>(&'a self, map: &'a mut IndexMap<String, Option<&'a str>>) -> &'a mut IndexMap<String, Option<&'a str>> {
        if let Some(h) = &self.headers {
            for name in &h.names {
                if let Some(&idx) = h.map.get(name.as_str()) {
                    if idx < self.values.len() {
                        map.insert(name.clone(), self.values[idx].as_deref());
                    }
                }
            }
        }
        map
    }

    /// Converts to an `IndexMap<String, Option<String>>` preserving header-declaration order.
    /// Last-occurrence semantics: duplicate headers point to the last index.
    /// Returns an empty map if no headers are set.
    pub fn to_map(&self) -> IndexMap<String, Option<String>> {
        let capacity = self.headers.as_ref().map(|h| h.names.len()).unwrap_or(0);
        let mut map = IndexMap::with_capacity(capacity);
        if let Some(h) = &self.headers {
            for name in &h.names {
                if let Some(&idx) = h.map.get(name.as_str()) {
                    if idx < self.values.len() {
                        map.insert(name.clone(), self.values[idx].clone());
                    }
                }
            }
        }
        map
    }

    /// Returns a reference to the shared Headers, if any.
    pub fn headers(&self) -> Option<&Rc<Headers>> {
        self.headers.as_ref()
    }
}

/// Formats values like Java's Arrays.toString: [a, null, b]
fn format_values_java(values: &[Option<String>]) -> String {
    let parts: Vec<String> = values
        .iter()
        .map(|v| match v {
            None => "null".to_string(),
            Some(s) => s.clone(),
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

impl fmt::Display for CsvRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let comment_str = match &self.comment {
            None => "null".to_string(),
            Some(c) => c.clone(),
        };
        write!(
            f,
            "CSVRecord [comment='{}', recordNumber={}, values={}]",
            comment_str,
            self.record_number,
            format_values_java(&self.values)
        )
    }
}

impl<'a> IntoIterator for &'a CsvRecord {
    type Item = Option<&'a str>;
    type IntoIter = std::iter::Map<
        std::slice::Iter<'a, Option<String>>,
        fn(&'a Option<String>) -> Option<&'a str>,
    >;

    fn into_iter(self) -> Self::IntoIter {
        self.values.iter().map(|v| v.as_deref())
    }
}
