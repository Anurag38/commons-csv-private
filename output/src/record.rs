use std::collections::HashMap;
use std::sync::Arc;

use crate::error::CsvError;

/// An immutable CSV record parsed from a CSV file.
#[derive(Debug, Clone)]
pub struct CSVRecord {
    /// Values in this record; `None` means the field matched the format's nullString.
    pub(crate) values: Vec<Option<String>>,
    pub(crate) header_map: Option<Arc<HashMap<String, usize>>>,
    pub(crate) comment: Option<String>,
    pub(crate) record_number: i64,
    pub(crate) character_position: i64,
    pub(crate) mutable: bool,
}

/// A mutable CSV record — same data as CSVRecord but with in-place mutation semantics.
#[derive(Debug, Clone)]
pub struct CSVMutableRecord(pub(crate) CSVRecord);

impl CSVRecord {
    /// Construct a new CSVRecord.
    pub fn new(
        values: Vec<Option<String>>,
        header_map: Option<Arc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
    ) -> Self {
        CSVRecord {
            values,
            header_map,
            comment,
            record_number,
            character_position,
            mutable: false,
        }
    }

    /// Returns value at the given 0-based index.
    /// Returns `Ok(None)` when the field matched the format's nullString.
    pub fn get(&self, index: usize) -> Result<Option<&str>, CsvError> {
        match self.values.get(index) {
            Some(opt) => Ok(opt.as_deref()),
            None => Err(CsvError::IllegalArgument(format!(
                "Index {} is out of bounds for CSVRecord with {} values",
                index,
                self.values.len()
            ))),
        }
    }

    /// Returns value by column name.
    /// Returns `Ok(None)` when the field matched the format's nullString.
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvError> {
        let map = self.header_map.as_ref().ok_or_else(|| {
            CsvError::IllegalState(
                "No header mapping was specified, the record values can't be accessed by name"
                    .to_string(),
            )
        })?;
        let idx = map.get(name).copied().ok_or_else(|| {
            let mut keys: Vec<&str> = map.keys().map(|s| s.as_str()).collect();
            keys.sort();
            CsvError::IllegalArgument(format!(
                "Mapping for {} not found, expected one of [{}]",
                name,
                keys.join(", ")
            ))
        })?;
        match self.values.get(idx) {
            Some(opt) => Ok(opt.as_deref()),
            None => Err(CsvError::IllegalArgument(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                idx,
                self.values.len()
            ))),
        }
    }

    /// Returns value by enum (uses enum's Display/to_string as the column name).
    pub fn get_by_enum<E: std::fmt::Display>(&self, e: E) -> Result<Option<&str>, CsvError> {
        self.get_by_name(&e.to_string())
    }

    /// Returns the number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Tells whether the record size matches the header size.
    pub fn is_consistent(&self) -> bool {
        match &self.header_map {
            None => true,
            Some(map) => map.len() == self.values.len(),
        }
    }

    /// Checks whether the given column name has a mapping.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.header_map
            .as_ref()
            .map(|m| m.contains_key(name))
            .unwrap_or(false)
    }

    /// Checks whether the given column name is mapped and has an in-bounds value.
    pub fn is_set(&self, name: &str) -> bool {
        self.header_map
            .as_ref()
            .and_then(|m| m.get(name).copied())
            .map(|idx| idx < self.values.len())
            .unwrap_or(false)
    }

    /// Copies the record into a new HashMap using the header mapping.
    /// Null values (nullString matches) are included as empty string.
    pub fn to_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        if let Some(header_map) = &self.header_map {
            for (k, &idx) in header_map.iter() {
                if idx < self.values.len() {
                    map.insert(
                        k.clone(),
                        self.values[idx].clone().unwrap_or_default(),
                    );
                }
            }
        }
        map
    }

    /// Inserts values into the given map using the header mapping. Returns the map for chaining.
    pub fn put_in<'a>(
        &self,
        map: &'a mut HashMap<String, String>,
    ) -> &'a mut HashMap<String, String> {
        if let Some(header_map) = &self.header_map {
            for (k, &idx) in header_map.iter() {
                if idx < self.values.len() {
                    map.insert(
                        k.clone(),
                        self.values[idx].clone().unwrap_or_default(),
                    );
                }
            }
        }
        map
    }

    /// Returns an iterator over the values (None = nullString match).
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|s| s.as_deref())
    }

    /// Returns the comment for this record, if any.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns the record number.
    pub fn record_number(&self) -> i64 {
        self.record_number
    }

    /// Returns the character position.
    pub fn character_position(&self) -> i64 {
        self.character_position
    }

    /// Returns the raw values slice (None = nullString match).
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }

    /// Returns whether this record is mutable.
    pub fn is_mutable(&self) -> bool {
        self.mutable
    }

    /// Returns a mutable version of this record.
    pub fn mutable(self) -> CSVMutableRecord {
        if self.mutable {
            CSVMutableRecord(self)
        } else {
            CSVMutableRecord(CSVRecord { mutable: true, ..self })
        }
    }

    /// Returns an immutable version of this record.
    pub fn immutable(self) -> CSVRecord {
        if self.mutable {
            CSVRecord { mutable: false, ..self }
        } else {
            self
        }
    }

    /// Returns a new record with the value at the given index replaced.
    pub fn with_value_at(self, index: usize, value: Option<String>) -> Result<CSVRecord, CsvError> {
        if index >= self.values.len() {
            return Err(CsvError::IllegalArgument(format!(
                "Index {} is out of bounds for CSVRecord with {} values",
                index,
                self.values.len()
            )));
        }
        let mut r = self.mutable();
        r.0.values[index] = value;
        Ok(r.0.immutable())
    }

    /// Returns a new record with the named column value replaced.
    pub fn with_value_named(self, name: &str, value: Option<String>) -> Result<CSVRecord, CsvError> {
        let idx = {
            let map = self.header_map.as_ref().ok_or_else(|| {
                CsvError::IllegalState(
                    "No header mapping was specified, the record values can't be accessed by name"
                        .to_string(),
                )
            })?;
            *map.get(name).ok_or_else(|| {
                let mut keys: Vec<&str> = map.keys().map(|s| s.as_str()).collect();
                keys.sort();
                CsvError::IllegalArgument(format!(
                    "Mapping for {} not found, expected one of [{}]",
                    name,
                    keys.join(", ")
                ))
            })?
        };
        let mut r = self.mutable();
        r.0.values[idx] = value;
        Ok(r.0.immutable())
    }

    /// Returns a new record with the given comment set.
    pub fn with_comment(self, comment: Option<String>) -> CSVRecord {
        let mut r = self.mutable();
        r.0.comment = comment;
        r.0.immutable()
    }
}

impl<'a> IntoIterator for &'a CSVRecord {
    type Item = Option<&'a str>;
    type IntoIter =
        std::iter::Map<std::slice::Iter<'a, Option<String>>, fn(&'a Option<String>) -> Option<&'a str>>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.iter().map(|s| s.as_deref())
    }
}

impl std::fmt::Display for CSVRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "CSVRecord [comment={:?}, mapping={:?}, recordNumber={}, values={:?}]",
            self.comment, self.header_map, self.record_number, self.values
        )
    }
}

// ─── CSVMutableRecord ────────────────────────────────────────────────────────

impl CSVMutableRecord {
    /// Construct a new CSVMutableRecord.
    pub fn new(
        values: Vec<Option<String>>,
        header_map: Option<Arc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
    ) -> Self {
        CSVMutableRecord(CSVRecord {
            values,
            header_map,
            comment,
            record_number,
            character_position,
            mutable: true,
        })
    }

    /// In-place set value at index.
    pub fn with_value_at(&mut self, index: usize, value: Option<String>) -> Result<&mut Self, CsvError> {
        if index >= self.0.values.len() {
            return Err(CsvError::IllegalArgument(format!(
                "Index {} is out of bounds for CSVRecord with {} values",
                index,
                self.0.values.len()
            )));
        }
        self.0.values[index] = value;
        Ok(self)
    }

    /// In-place set value by name.
    pub fn with_value_named(&mut self, name: &str, value: Option<String>) -> Result<&mut Self, CsvError> {
        let idx = {
            let map = self.0.header_map.as_ref().ok_or_else(|| {
                CsvError::IllegalState(
                    "No header mapping was specified, the record values can't be accessed by name"
                        .to_string(),
                )
            })?;
            *map.get(name).ok_or_else(|| {
                let mut keys: Vec<&str> = map.keys().map(|s| s.as_str()).collect();
                keys.sort();
                CsvError::IllegalArgument(format!(
                    "Mapping for {} not found, expected one of [{}]",
                    name,
                    keys.join(", ")
                ))
            })?
        };
        self.0.values[idx] = value;
        Ok(self)
    }

    /// In-place set comment.
    pub fn with_comment(&mut self, comment: Option<String>) -> &mut Self {
        self.0.comment = comment;
        self
    }

    /// Freeze into an immutable CSVRecord.
    pub fn immutable(self) -> CSVRecord {
        CSVRecord { mutable: false, ..self.0 }
    }

    pub fn get(&self, index: usize) -> Result<Option<&str>, CsvError> { self.0.get(index) }
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvError> { self.0.get_by_name(name) }
    pub fn get_by_enum<E: std::fmt::Display>(&self, e: E) -> Result<Option<&str>, CsvError> { self.0.get_by_enum(e) }
    pub fn size(&self) -> usize { self.0.size() }
    pub fn is_consistent(&self) -> bool { self.0.is_consistent() }
    pub fn is_mapped(&self, name: &str) -> bool { self.0.is_mapped(name) }
    pub fn is_set(&self, name: &str) -> bool { self.0.is_set(name) }
    pub fn to_map(&self) -> HashMap<String, String> { self.0.to_map() }
    pub fn put_in<'a>(&self, map: &'a mut HashMap<String, String>) -> &'a mut HashMap<String, String> { self.0.put_in(map) }
    pub fn comment(&self) -> Option<&str> { self.0.comment() }
    pub fn record_number(&self) -> i64 { self.0.record_number() }
    pub fn character_position(&self) -> i64 { self.0.character_position() }
    pub fn values(&self) -> &[Option<String>] { self.0.values() }
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> { self.0.iter() }
    pub fn is_mutable(&self) -> bool { true }
}

impl<'a> IntoIterator for &'a CSVMutableRecord {
    type Item = Option<&'a str>;
    type IntoIter =
        std::iter::Map<std::slice::Iter<'a, Option<String>>, fn(&'a Option<String>) -> Option<&'a str>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.values.iter().map(|s| s.as_deref())
    }
}
