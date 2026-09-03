use std::collections::HashMap;
use std::fmt;

use crate::error::CsvError;

/// An ordered header mapping: preserves insertion order, supports case-insensitive lookup.
#[derive(Debug, Clone)]
pub struct HeaderMapping {
    /// Ordered entries: (original_name, index)
    entries: Vec<(String, usize)>,
}

impl HeaderMapping {
    pub fn new(entries: Vec<(String, usize)>) -> Self {
        HeaderMapping { entries }
    }

    pub fn from_map(map: HashMap<String, usize>) -> Self {
        let mut entries: Vec<(String, usize)> = map.into_iter().collect();
        // Sort by index to preserve insertion order semantics
        entries.sort_by_key(|(_, idx)| *idx);
        HeaderMapping { entries }
    }

    pub fn get(&self, name: &str) -> Option<usize> {
        // Exact match first
        for (k, v) in &self.entries {
            if k == name {
                return Some(*v);
            }
        }
        None
    }

    pub fn get_ignore_case(&self, name: &str) -> Option<usize> {
        let lower = name.to_lowercase();
        for (k, v) in &self.entries {
            if k.to_lowercase() == lower {
                return Some(*v);
            }
        }
        None
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn keys(&self) -> Vec<&str> {
        self.entries.iter().map(|(k, _)| k.as_str()).collect()
    }

    pub fn entries(&self) -> &[(String, usize)] {
        &self.entries
    }
}

impl fmt::Display for HeaderMapping {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{")?;
        for (i, (k, v)) in self.entries.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{}={}", k, v)?;
        }
        write!(f, "}}")
    }
}

/// Mutability marker for CSVRecord
#[derive(Debug, Clone, PartialEq)]
pub enum Mutability {
    Immutable,
    Mutable,
}

/// A CSV record parsed from a CSV file.
/// Values may be None to represent null strings (when CSVFormat has a null_string configured).
#[derive(Debug, Clone)]
pub struct CSVRecord {
    pub values: Vec<Option<String>>,
    pub mapping: Option<HeaderMapping>,
    pub comment: Option<String>,
    pub record_number: u64,
    pub character_position: u64,
    mutability: Mutability,
}

impl CSVRecord {
    /// Create a new immutable CSVRecord
    pub fn new(
        values: Vec<Option<String>>,
        mapping: Option<HeaderMapping>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
    ) -> Self {
        CSVRecord {
            values,
            mapping,
            comment,
            record_number,
            character_position,
            mutability: Mutability::Immutable,
        }
    }

    /// Create a new mutable CSVRecord
    pub fn new_mutable(
        values: Vec<Option<String>>,
        mapping: Option<HeaderMapping>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
    ) -> Self {
        CSVRecord {
            values,
            mapping,
            comment,
            record_number,
            character_position,
            mutability: Mutability::Mutable,
        }
    }

    /// Convenience: build from a plain HashMap (for parser integration)
    pub fn with_hashmap(
        values: Vec<Option<String>>,
        header_map: Option<HashMap<String, usize>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
    ) -> Self {
        let mapping = header_map.map(HeaderMapping::from_map);
        CSVRecord::new(values, mapping, comment, record_number, character_position)
    }

    // ---- accessors ----

    /// Get value by index. Returns error if out of range.
    pub fn get_by_index(&self, i: usize) -> Result<Option<&str>, CsvError> {
        self.values
            .get(i)
            .map(|v| v.as_deref())
            .ok_or_else(|| CsvError::IllegalArgument(format!("Index {} is out of bounds (size={})", i, self.values.len())))
    }

    /// Get the index for a header name. Returns error if no mapping or name not found.
    fn get_index(&self, name: &str) -> Result<usize, CsvError> {
        let mapping = self.mapping.as_ref().ok_or_else(|| {
            CsvError::IllegalState(
                "No header mapping was specified, the record values can't be accessed by name"
                    .to_string(),
            )
        })?;
        mapping.get(name).ok_or_else(|| {
            let keys = mapping.keys();
            // Java: mapping.keySet().toString() renders as [a, b] (no quotes, ', ' separator)
            CsvError::IllegalArgument(format!(
                "Mapping for {} not found, expected one of [{}]",
                name,
                keys.join(", ")
            ))
        })
    }

    /// Get value by name. Returns error if no mapping or name not found.
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvError> {
        let idx = self.get_index(name)?;
        self.values.get(idx).map(|v| v.as_deref()).ok_or_else(|| {
            CsvError::IllegalArgument(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                idx,
                self.values.len()
            ))
        })
    }

    /// Get value by enum (using enum's Display/name).
    pub fn get_by_enum<E: fmt::Display>(&self, e: E) -> Result<Option<&str>, CsvError> {
        self.get_by_name(&e.to_string())
    }

    /// Returns the character position of this record in the source.
    pub fn get_character_position(&self) -> u64 {
        self.character_position
    }

    /// Returns the comment attached to this record, if any.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns the record number.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns true if mapping is None OR mapping.len() == values.len().
    pub fn is_consistent(&self) -> bool {
        match &self.mapping {
            None => true,
            Some(m) => m.len() == self.values.len(),
        }
    }

    /// Returns true if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Returns true if a column with the given name is mapped.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.mapping.as_ref().map_or(false, |m| m.contains_key(name))
    }

    /// Returns true if the column with the given name is mapped AND has a value.
    pub fn is_set(&self, name: &str) -> bool {
        if let Some(mapping) = &self.mapping {
            if let Some(idx) = mapping.get(name) {
                return idx < self.values.len();
            }
        }
        false
    }

    /// Returns the number of values.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns true if this record is mutable.
    pub fn is_mutable(&self) -> bool {
        self.mutability == Mutability::Mutable
    }

    /// Returns an iterator over the values (as Option<&str>).
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    /// Returns a snapshot HashMap of header->value. Empty if no mapping.
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let mut map = HashMap::new();
        if let Some(mapping) = &self.mapping {
            for (name, idx) in mapping.entries() {
                if *idx < self.values.len() {
                    map.insert(name.clone(), self.values[*idx].clone());
                }
            }
        }
        map
    }

    // ---- mutating (in-place for mutable, copy for immutable) ----

    /// Return a record with the value at `index` set to `value`.
    /// If mutable, mutates in place and returns self. If immutable, copies.
    /// Panics on out-of-range index, mirroring Java's ArrayIndexOutOfBoundsException.
    pub fn with_value_by_index(mut self, index: usize, value: Option<String>) -> Self {
        if self.is_mutable() {
            self.values[index] = value; // panics on OOB, mirroring Java ArrayIndexOutOfBoundsException
            self
        } else {
            let mut r = self.to_mutable_copy();
            r.values[index] = value; // panics on OOB
            r
        }
    }

    /// Return a record with the value for `name` set to `value`.
    /// Panics on out-of-range index (after header lookup), mirroring Java's ArrayIndexOutOfBoundsException.
    pub fn with_value_by_name(mut self, name: &str, value: Option<String>) -> Result<Self, CsvError> {
        let idx = self.get_index(name)?;
        if self.is_mutable() {
            self.values[idx] = value; // panics on OOB, mirroring Java ArrayIndexOutOfBoundsException
            Ok(self)
        } else {
            let mut r = self.to_mutable_copy();
            r.values[idx] = value; // panics on OOB
            Ok(r)
        }
    }

    /// Return a record with the comment set.
    pub fn with_comment(mut self, comment: Option<String>) -> Self {
        if self.is_mutable() {
            self.comment = comment;
            self
        } else {
            let mut r = self.to_mutable_copy();
            r.comment = comment;
            r
        }
    }

    /// Return an immutable copy/freeze of this record.
    pub fn immutable(self) -> Self {
        if self.is_mutable() {
            CSVRecord {
                mutability: Mutability::Immutable,
                ..self
            }
        } else {
            self
        }
    }

    /// Return a mutable version. If already mutable, returns self. Otherwise copies.
    pub fn mutable(self) -> Self {
        if self.is_mutable() {
            self
        } else {
            self.to_mutable_copy()
        }
    }

    fn to_mutable_copy(self) -> Self {
        CSVRecord {
            mutability: Mutability::Mutable,
            ..self
        }
    }
}

impl fmt::Display for CSVRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Match Java: CSVRecord [comment=.., mapping=.., recordNumber=.., values=..]
        write!(
            f,
            "CSVRecord [comment={}, mapping={}, recordNumber={}, values={:?}]",
            self.comment.as_deref().unwrap_or("null"),
            self.mapping
                .as_ref()
                .map(|m| m.to_string())
                .unwrap_or_else(|| "null".to_string()),
            self.record_number,
            self.values
                .iter()
                .map(|v| v.as_deref().unwrap_or("null"))
                .collect::<Vec<_>>()
        )
    }
}

// Keep legacy field names for compatibility with scaffold (parser may use these)
impl CSVRecord {
    /// Legacy: header_map field access
    pub fn header_map(&self) -> Option<&HeaderMapping> {
        self.mapping.as_ref()
    }
}
