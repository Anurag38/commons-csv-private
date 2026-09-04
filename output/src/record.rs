use std::collections::HashMap;
use std::fmt;
use indexmap::IndexMap;

/// A CSV record parsed from a CSV file.
///
/// Mirrors Java's `CSVRecord` and `CSVMutableRecord`.
/// Values may be `None` (when the field equals the format's `nullString`).
#[derive(Debug, Clone)]
pub struct CSVRecord {
    /// Field values; `None` represents a null value (Java nullString match).
    pub(crate) values: Vec<Option<String>>,
    /// Mapping from header name -> column index (insertion-ordered, shared from parser).
    pub(crate) mapping: Option<IndexMap<String, usize>>,
    /// 1-based record number.
    pub(crate) record_number: u64,
    /// Character offset of the start of the record.
    pub(crate) character_position: u64,
    /// Optional comment attached to this record.
    pub(crate) comment: Option<String>,
    /// Whether this record is mutable (mirrors CSVMutableRecord subclass).
    pub(crate) is_mutable: bool,
}

impl CSVRecord {
    /// Construct an immutable record (mirrors `CSVRecord` constructor).
    pub fn new(
        values: Vec<Option<String>>,
        mapping: Option<IndexMap<String, usize>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
    ) -> Self {
        Self {
            values,
            mapping,
            record_number,
            character_position,
            comment,
            is_mutable: false,
        }
    }

    /// Construct a mutable record (mirrors `CSVMutableRecord` constructor).
    pub fn new_mutable(
        values: Vec<Option<String>>,
        mapping: Option<IndexMap<String, usize>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
    ) -> Self {
        Self {
            values,
            mapping,
            record_number,
            character_position,
            comment,
            is_mutable: true,
        }
    }

    // -----------------------------------------------------------------------
    // Field accessors
    // -----------------------------------------------------------------------

    /// Return the value at the given 0-based column index.
    /// Returns `None` for a null value; panics on out-of-bounds (mirrors Java `values[i]`).
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values[index].as_deref()
    }

    /// Return the value for the given header name.
    ///
    /// # Errors (returned as `Result`)
    /// - `Err("no header mapping")` if no mapping was provided (Java `IllegalStateException`)
    /// - `Err("name not mapped")` if the name is not in the mapping (Java `IllegalArgumentException`)
    /// - `Err("index out of range")` if the record is shorter than the mapped index (Java `IllegalArgumentException`)
    ///
    /// Note: if the mapping was built with lowercase keys (ignore_header_case), the lookup is
    /// also lowercased here so callers can use the original-case name.
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, String> {
        let mapping = self.mapping.as_ref().ok_or_else(|| {
            "No header mapping was specified, the record values can't be accessed by name".to_string()
        })?;
        // Try exact key first; if miss, try lowercase (handles ignore_header_case maps).
        let idx_opt = mapping.get(name).or_else(|| {
            let lower = name.to_lowercase();
            mapping.get(lower.as_str())
        });
        let &idx = idx_opt.ok_or_else(|| {
            format!("Mapping for {} not found, expected one of {:?}", name, mapping.keys().collect::<Vec<_>>())
        })?;
        if idx >= self.values.len() {
            return Err(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name, idx, self.values.len()
            ));
        }
        Ok(self.values[idx].as_deref())
    }

    /// Return the value for an enum whose `Display`/`to_string` gives the column name.
    pub fn get_by_enum(&self, e: &str) -> Result<Option<&str>, String> {
        self.get_by_name(e)
    }

    // -----------------------------------------------------------------------
    // Metadata
    // -----------------------------------------------------------------------

    /// Number of fields in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// `true` if the record has the same number of fields as the header (or no header).
    pub fn is_consistent(&self) -> bool {
        match &self.mapping {
            None => true,
            Some(m) => m.len() == self.values.len(),
        }
    }

    /// `true` if a column with the given name is present in the mapping.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.mapping.as_ref().map_or(false, |m| m.contains_key(name))
    }

    /// `true` if the column `name` is mapped AND the record has a value at that index.
    pub fn is_set(&self, name: &str) -> bool {
        match &self.mapping {
            None => false,
            Some(m) => m.get(name).map_or(false, |&idx| idx < self.values.len()),
        }
    }

    /// `true` if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Return the comment, if any.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Return the 1-based record number.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Return the character position of the start of this record.
    pub fn get_character_position(&self) -> u64 {
        self.character_position
    }

    // -----------------------------------------------------------------------
    // Mutable / immutable
    // -----------------------------------------------------------------------

    /// Whether this record is mutable (mirrors `CSVMutableRecord.isMutable()`).
    pub fn is_mutable(&self) -> bool {
        self.is_mutable
    }

    /// Return an immutable copy of this record (or self if already immutable).
    pub fn immutable(self) -> CSVRecord {
        if self.is_mutable {
            CSVRecord { is_mutable: false, ..self }
        } else {
            self
        }
    }

    /// Return a mutable copy of this record (or self if already mutable).
    pub fn mutable(self) -> CSVRecord {
        if self.is_mutable {
            self
        } else {
            CSVRecord { is_mutable: true, ..self }
        }
    }

    // -----------------------------------------------------------------------
    // put / withValue / withComment
    // -----------------------------------------------------------------------

    /// Set a value by index in-place (package-private in Java; exposed for parser).
    pub fn put(&mut self, index: usize, value: Option<String>) {
        self.values[index] = value;
    }

    /// Set a value by name in-place.
    pub fn put_by_name(&mut self, name: &str, value: Option<String>) -> Result<(), String> {
        let idx = self.get_index(name)?;
        self.values[idx] = value;
        Ok(())
    }

    fn get_index(&self, name: &str) -> Result<usize, String> {
        let mapping = self.mapping.as_ref().ok_or_else(|| {
            "No header mapping was specified".to_string()
        })?;
        mapping.get(name).copied().ok_or_else(|| {
            format!("Mapping for {} not found, expected one of {:?}", name, mapping.keys().collect::<Vec<_>>())
        })
    }

    /// Return a (possibly mutable) record with the value at `index` replaced.
    /// On immutable record → returns a mutable copy; on mutable → mutates in place.
    pub fn with_value(mut self, index: usize, value: Option<String>) -> CSVRecord {
        if !self.is_mutable {
            let mut r = CSVRecord { is_mutable: true, ..self };
            r.values[index] = value;
            r
        } else {
            self.values[index] = value;
            self
        }
    }

    /// Return a (possibly mutable) record with the named value replaced.
    pub fn with_value_by_name(mut self, name: &str, value: Option<String>) -> Result<CSVRecord, String> {
        let idx = self.get_index(name)?;
        if !self.is_mutable {
            let mut r = CSVRecord { is_mutable: true, ..self };
            r.values[idx] = value;
            Ok(r)
        } else {
            self.values[idx] = value;
            Ok(self)
        }
    }

    /// Return a record with the comment replaced.
    pub fn with_comment(mut self, comment: Option<String>) -> CSVRecord {
        if !self.is_mutable {
            CSVRecord { is_mutable: true, comment, ..self }
        } else {
            self.comment = comment;
            self
        }
    }

    // -----------------------------------------------------------------------
    // Iteration / conversion
    // -----------------------------------------------------------------------

    /// Iterate over field values.
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    /// Copy this record into a `HashMap<name, value>` for all mapped columns within range.
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let mut map = HashMap::new();
        if let Some(mapping) = &self.mapping {
            for (name, &idx) in mapping {
                if idx < self.values.len() {
                    map.insert(name.clone(), self.values[idx].clone());
                }
            }
        }
        map
    }
}

impl fmt::Display for CSVRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Java: "CSVRecord [comment=..., mapping=..., recordNumber=..., values=[...]]"
        let comment_str = match &self.comment {
            Some(c) => c.clone(),
            None => "null".to_string(),
        };
        let mapping_str = match &self.mapping {
            None => "null".to_string(),
            Some(m) => {
                let pairs: Vec<String> = m.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
                format!("{{{}}}", pairs.join(", "))
            }
        };
        let values_str = {
            let parts: Vec<String> = self.values.iter().map(|v| match v {
                Some(s) => s.clone(),
                None => "null".to_string(),
            }).collect();
            format!("[{}]", parts.join(", "))
        };
        write!(
            f,
            "CSVRecord [comment={}, mapping={}, recordNumber={}, values={}]",
            comment_str, mapping_str, self.record_number, values_str
        )
    }
}

impl<'a> IntoIterator for &'a CSVRecord {
    type Item = Option<&'a str>;
    type IntoIter = std::iter::Map<std::slice::Iter<'a, Option<String>>, fn(&Option<String>) -> Option<&str>>;

    fn into_iter(self) -> Self::IntoIter {
        fn map_opt(v: &Option<String>) -> Option<&str> { v.as_deref() }
        self.values.iter().map(map_opt)
    }
}
