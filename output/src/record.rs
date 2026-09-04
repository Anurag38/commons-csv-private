use std::collections::HashMap;
use crate::error::CsvError;

/// A CSV record parsed from a CSV file.
/// The `mutable` flag mirrors CSVMutableRecord: when true, `with_value` mutates
/// in place instead of copying.
#[derive(Debug, Clone)]
pub struct CSVRecord {
    pub(crate) values: Vec<Option<String>>,
    pub(crate) mapping: Option<HashMap<String, usize>>,
    pub(crate) comment: Option<String>,
    pub(crate) record_number: u64,
    pub(crate) character_position: u64,
    pub(crate) mutable: bool,
}

impl CSVRecord {
    pub fn new(
        values: Vec<Option<String>>,
        mapping: Option<HashMap<String, usize>>,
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
            mutable: false,
        }
    }

    // ---- index helpers ----

    fn get_index(&self, name: &str) -> Result<usize, CsvError> {
        let m = self.mapping.as_ref().ok_or_else(|| {
            CsvError::IllegalState(
                "No header mapping was specified, the record values can't be accessed by name"
                    .to_string(),
            )
        })?;
        m.get(name).copied().ok_or_else(|| {
            let keys: Vec<&str> = m.keys().map(|s| s.as_str()).collect();
            CsvError::IllegalArgument(format!(
                "Mapping for {} not found, expected one of [{}]",
                name, keys.join(", ")
            ))
        })
    }

    // ---- accessors ----

    /// Get value by index (panics on out-of-bounds, matching Java ArrayIndexOutOfBounds).
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values[index].as_deref()
    }

    /// Get value by column name.
    /// IllegalState if no mapping; IllegalArgument if name not found or index >= len.
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvError> {
        // get_index checks for mapping presence first
        let mapping = self.mapping.as_ref().ok_or_else(|| {
            CsvError::IllegalState(
                "No header mapping was specified, the record values can't be accessed by name"
                    .to_string(),
            )
        })?;
        let idx = mapping.get(name).copied().ok_or_else(|| {
            let keys: Vec<&str> = mapping.keys().map(|s| s.as_str()).collect();
            CsvError::IllegalArgument(format!(
                "Mapping for {} not found, expected one of [{}]",
                name, keys.join(", ")
            ))
        })?;
        if idx >= self.values.len() {
            return Err(CsvError::IllegalArgument(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                idx,
                self.values.len()
            )));
        }
        Ok(self.values[idx].as_deref())
    }

    /// Get value by enum variant (uses Display/to_string of the variant name).
    pub fn get_by_enum(&self, name: &str) -> Result<Option<&str>, CsvError> {
        self.get_by_name(name)
    }

    /// Return the character position of this record in the source.
    pub fn get_character_position(&self) -> u64 {
        self.character_position
    }

    /// Return the comment for this record.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Return the record number.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Return the number of values.
    pub fn size(&self) -> usize {
        self.values.len()
    }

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

    /// Whether a column is mapped and has a value within range.
    pub fn is_set(&self, name: &str) -> bool {
        self.mapping
            .as_ref()
            .and_then(|m| m.get(name))
            .map_or(false, |&i| i < self.values.len())
    }

    /// Whether this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Convert to a HashMap (only columns whose index < values.len()).
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let mut map = HashMap::new();
        if let Some(m) = &self.mapping {
            for (key, &col) in m {
                if col < self.values.len() {
                    map.insert(key.clone(), self.values[col].clone());
                }
            }
        }
        map
    }

    /// Return values as a list.
    pub fn to_list(&self) -> Vec<Option<String>> {
        self.values.clone()
    }

    /// Return an iterator over raw string values.
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    // ---- put (package-private equivalent) ----

    pub(crate) fn put_index(&mut self, index: usize, value: Option<String>) {
        self.values[index] = value;
    }

    pub(crate) fn put_name(&mut self, name: &str, value: Option<String>) -> Result<(), CsvError> {
        let idx = self.get_index(name)?;
        self.values[idx] = value;
        Ok(())
    }

    // ---- mutable / immutable ----

    /// Return whether this record is mutable.
    pub fn is_mutable(&self) -> bool {
        self.mutable
    }

    /// Return a mutable version of this record.
    /// If already mutable, returns a clone (Rust ownership precludes returning self).
    pub fn mutable(self) -> Self {
        if self.mutable {
            self
        } else {
            CSVRecord { mutable: true, ..self }
        }
    }

    /// Return an immutable version of this record.
    pub fn immutable(self) -> Self {
        if self.mutable {
            CSVRecord { mutable: false, ..self }
        } else {
            self
        }
    }

    // ---- with_value / with_comment ----

    /// Return a record with value set by index.
    /// If mutable: mutates a clone (Rust can't mutate+return self without consuming).
    /// Matches Java: immutable copies, mutable in-place.
    pub fn with_value_at(mut self, index: usize, value: Option<String>) -> Self {
        if !self.mutable {
            self.mutable = true;
        }
        self.values[index] = value;
        self
    }

    /// Return a record with value set by column name.
    pub fn with_value_named(mut self, name: &str, value: Option<String>) -> Result<Self, CsvError> {
        let idx = self.get_index(name)?;
        if !self.mutable {
            self.mutable = true;
        }
        self.values[idx] = value;
        Ok(self)
    }

    /// Return a record with the comment set.
    pub fn with_comment(mut self, comment: Option<String>) -> Self {
        if !self.mutable {
            self.mutable = true;
        }
        self.comment = comment;
        self
    }

    /// Return a reference to the raw values slice.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }
}

impl std::fmt::Display for CSVRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "CSVRecord [comment={:?}, mapping={:?}, recordNumber={}, values={:?}]",
            self.comment, self.mapping, self.record_number, self.values
        )
    }
}
