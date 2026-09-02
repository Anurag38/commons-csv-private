// Port of CSVRecord.java and CSVMutableRecord.java

use std::collections::HashMap;
use std::rc::Rc;
use crate::{CsvError, Result};

/// An (optionally mutable) CSV record, porting CSVRecord + CSVMutableRecord.
///
/// Use `CSVRecord::new_immutable` / `CSVRecord::new_mutable` to construct.
/// `is_mutable()` reports which flavour this record is.
/// `mutable()` / `immutable()` convert between them, matching Java assertSame /
/// assertNotSame semantics:
///   - immutable.immutable()  == self  (same; no copy)
///   - immutable.mutable()    != self  (new mutable copy)
///   - mutable.mutable()      == self  (same; no copy)
///   - mutable.immutable()    != self  (new immutable copy)
#[derive(Debug, Clone)]
pub struct CSVRecord {
    values: Vec<String>,
    /// Shared header mapping (name -> column index). Shared via Rc as in Java.
    mapping: Option<Rc<HashMap<String, usize>>>,
    comment: Option<String>,
    record_number: i64,
    character_position: i64,
    mutable: bool,
}

impl CSVRecord {
    // ------------------------------------------------------------------ ctors

    /// Create an immutable record (mirrors CSVRecord constructor).
    pub fn new_immutable(
        values: Vec<String>,
        mapping: Option<Rc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
    ) -> Self {
        CSVRecord { values, mapping, comment, record_number, character_position, mutable: false }
    }

    /// Create a mutable record (mirrors CSVMutableRecord constructor).
    pub fn new_mutable(
        values: Vec<String>,
        mapping: Option<Rc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
    ) -> Self {
        CSVRecord { values, mapping, comment, record_number, character_position, mutable: true }
    }

    // ------------------------------------------------------------------ identity

    /// Returns true if this record is mutable (CSVMutableRecord equivalent).
    pub fn is_mutable(&self) -> bool {
        self.mutable
    }

    /// Return an immutable version of this record.
    ///
    /// If already immutable, returns self (assertSame semantics).
    /// If mutable, returns a new frozen copy (assertNotSame semantics).
    pub fn immutable(self) -> Self {
        if self.mutable {
            // freeze: make a copy with mutable=false
            CSVRecord {
                values: self.values.clone(),
                mapping: self.mapping.clone(),
                comment: self.comment.clone(),
                record_number: self.record_number,
                character_position: self.character_position,
                mutable: false,
            }
        } else {
            self // assertSame: return self unchanged
        }
    }

    /// Return a mutable version of this record.
    ///
    /// If already mutable, returns self (assertSame semantics).
    /// If immutable, returns a new mutable copy (assertNotSame semantics).
    pub fn mutable(self) -> Self {
        if self.mutable {
            self // assertSame: return self unchanged
        } else {
            // thaw: make a copy with mutable=true
            CSVRecord {
                values: self.values.clone(),
                mapping: self.mapping.clone(),
                comment: self.comment.clone(),
                record_number: self.record_number,
                character_position: self.character_position,
                mutable: true,
            }
        }
    }

    // ------------------------------------------------------------------ access

    /// Get value by 0-based column index.
    /// Returns None for out-of-range (mirrors Java ArrayIndexOutOfBoundsException).
    pub fn get_by_index(&self, index: usize) -> Option<&str> {
        self.values.get(index).map(|s| s.as_str())
    }

    /// Get value by column name.
    ///
    /// Errors:
    ///   - `InvalidFormat` (IllegalStateException) if no mapping exists.
    ///   - `InvalidFormat` (IllegalArgumentException) if name is not mapped.
    ///   - `InvalidFormat` (IllegalArgumentException / out-of-bounds) if index > values length.
    pub fn get_by_name(&self, name: &str) -> Result<&str> {
        let mapping = self.mapping.as_ref().ok_or_else(|| {
            CsvError::InvalidFormat(
                "No header mapping was specified, the record values can't be accessed by name"
                    .into(),
            )
        })?;
        let &idx = mapping.get(name).ok_or_else(|| {
            CsvError::InvalidFormat(format!(
                "Mapping for {} not found, expected one of {:?}",
                name,
                mapping.keys().collect::<Vec<_>>()
            ))
        })?;
        self.values.get(idx).map(|s| s.as_str()).ok_or_else(|| {
            CsvError::InvalidFormat(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                idx,
                self.values.len()
            ))
        })
    }

    /// Number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Whether the header contains the given column name.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.mapping.as_ref().map(|m| m.contains_key(name)).unwrap_or(false)
    }

    /// Whether the column is mapped AND the index is within the values slice.
    pub fn is_set(&self, name: &str) -> bool {
        self.mapping
            .as_ref()
            .and_then(|m| m.get(name))
            .map(|&idx| idx < self.values.len())
            .unwrap_or(false)
    }

    /// True if mapping is None OR mapping.len() == values.len().
    pub fn is_consistent(&self) -> bool {
        self.mapping.as_ref().map(|m| m.len() == self.values.len()).unwrap_or(true)
    }

    /// Returns the comment, if any.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// True if a comment is present.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Record number (0-based as given at construction; parser sets 1-based).
    pub fn get_record_number(&self) -> i64 {
        self.record_number
    }

    /// Character position of the start of this record in the source stream.
    pub fn get_character_position(&self) -> i64 {
        self.character_position
    }

    /// Iterator over the values of this record.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.values.iter().map(|s| s.as_str())
    }

    /// Shared reference to the mapping (for parser use).
    pub fn mapping(&self) -> Option<&Rc<HashMap<String, usize>>> {
        self.mapping.as_ref()
    }

    /// Build a HashMap of column-name -> value (only columns within bounds).
    pub fn to_map(&self) -> HashMap<String, String> {
        match &self.mapping {
            None => HashMap::new(),
            Some(m) => {
                let mut map = HashMap::with_capacity(m.len());
                for (key, &idx) in m.as_ref() {
                    if let Some(val) = self.values.get(idx) {
                        map.insert(key.clone(), val.clone());
                    }
                }
                map
            }
        }
    }

    // ------------------------------------------------------------------ mutation builders

    fn get_index(&self, name: &str) -> Result<usize> {
        let mapping = self.mapping.as_ref().ok_or_else(|| {
            CsvError::InvalidFormat(
                "No header mapping was specified, the record values can't be accessed by name"
                    .into(),
            )
        })?;
        mapping.get(name).copied().ok_or_else(|| {
            CsvError::InvalidFormat(format!(
                "Mapping for {} not found, expected one of {:?}",
                name,
                mapping.keys().collect::<Vec<_>>()
            ))
        })
    }

    /// Return a record with the given index set to value.
    ///
    /// Immutable: creates a mutable copy, sets the value, returns the copy.
    /// Mutable:   mutates self in place and returns self.
    pub fn with_value_at(mut self, index: usize, value: String) -> Self {
        if !self.mutable {
            // Make a mutable copy
            let mut copy = CSVRecord {
                values: self.values.clone(),
                mapping: self.mapping.clone(),
                comment: self.comment.clone(),
                record_number: self.record_number,
                character_position: self.character_position,
                mutable: true,
            };
            copy.values[index] = value;
            copy
        } else {
            self.values[index] = value;
            self
        }
    }

    /// Return a record with the named column set to value.
    pub fn with_value(self, name: &str, value: String) -> Result<Self> {
        let idx = self.get_index(name)?;
        Ok(self.with_value_at(idx, value))
    }

    /// Return a record with the comment set.
    ///
    /// Immutable: creates a mutable copy.
    /// Mutable:   mutates self in place.
    pub fn with_comment(self, comment: Option<String>) -> Self {
        if !self.mutable {
            CSVRecord {
                values: self.values.clone(),
                mapping: self.mapping.clone(),
                comment,
                record_number: self.record_number,
                character_position: self.character_position,
                mutable: true,
            }
        } else {
            CSVRecord { comment, ..self }
        }
    }

    // ------------------------------------------------------------------ raw access (parser)

    /// Raw access to values slice (for parser/printer use).
    pub fn values(&self) -> &[String] {
        &self.values
    }

    // ------------------------------------------------------------------ compatibility helpers

    /// Compatibility constructor matching the parser's call-site signature.
    /// Accepts a plain `Option<HashMap<String, usize>>` (not Rc-wrapped) and u64 positions.
    pub fn new(
        values: Vec<String>,
        mapping: Option<HashMap<String, usize>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
    ) -> Self {
        CSVRecord::new_immutable(
            values,
            mapping.map(Rc::new),
            comment,
            record_number as i64,
            character_position as i64,
        )
    }

    /// Compatibility get-by-index (matches parser's `rec.get(i)` usage).
    pub fn get(&self, index: usize) -> Option<&str> {
        self.get_by_index(index)
    }
}

impl IntoIterator for CSVRecord {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.into_iter()
    }
}

/// Alias exposed for integration probes that reference CSVMutableRecord by name.
/// A mutable record is just a CSVRecord with `is_mutable() == true`.
pub type CSVMutableRecord = CSVRecord;

// ===================================================================== tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    fn make_header() -> Rc<HashMap<String, usize>> {
        let mut h = HashMap::new();
        h.insert("first".to_string(), 0);
        h.insert("second".to_string(), 1);
        h.insert("third".to_string(), 2);
        Rc::new(h)
    }

    fn values() -> Vec<String> {
        vec!["A".to_string(), "B".to_string(), "C".to_string()]
    }

    fn immutable_record() -> CSVRecord {
        CSVRecord::new_immutable(values(), None, None, 0, -1)
    }

    fn immutable_record_with_header() -> CSVRecord {
        CSVRecord::new_immutable(values(), Some(make_header()), None, 0, -1)
    }

    fn mutable_record() -> CSVRecord {
        CSVRecord::new_mutable(values(), None, None, 0, -1)
    }

    fn mutable_record_with_header() -> CSVRecord {
        CSVRecord::new_mutable(values(), Some(make_header()), None, 0, -1)
    }

    // ---- get by index ----

    #[test]
    fn test_get_by_index() {
        let r = immutable_record();
        assert_eq!(r.get_by_index(0), Some("A"));
        assert_eq!(r.get_by_index(1), Some("B"));
        assert_eq!(r.get_by_index(2), Some("C"));
    }

    #[test]
    fn test_get_by_index_out_of_bounds() {
        let r = immutable_record();
        assert_eq!(r.get_by_index(usize::MAX), None);
    }

    // ---- get by name ----

    #[test]
    fn test_get_by_name() {
        let r = immutable_record_with_header();
        assert_eq!(r.get_by_name("first").unwrap(), "A");
        assert_eq!(r.get_by_name("second").unwrap(), "B");
        assert_eq!(r.get_by_name("third").unwrap(), "C");
    }

    #[test]
    fn test_get_by_name_no_header() {
        let r = immutable_record();
        // IllegalStateException equivalent
        assert!(r.get_by_name("first").is_err());
    }

    #[test]
    fn test_get_by_name_unknown() {
        let r = immutable_record_with_header();
        // IllegalArgumentException equivalent
        assert!(r.get_by_name("fourth").is_err());
    }

    #[test]
    fn test_get_by_name_inconsistent() {
        let mut h = HashMap::new();
        h.insert("first".to_string(), 0);
        h.insert("second".to_string(), 1);
        h.insert("third".to_string(), 2);
        h.insert("fourth".to_string(), 4); // index beyond values
        let r = CSVRecord::new_immutable(values(), Some(Rc::new(h)), None, 0, -1);
        // index 4 is out of range -> error
        assert!(r.get_by_name("fourth").is_err());
    }

    // ---- size ----

    #[test]
    fn test_size() {
        assert_eq!(immutable_record().size(), 3);
    }

    // ---- is_consistent ----

    #[test]
    fn test_is_consistent() {
        assert!(immutable_record().is_consistent());
        assert!(immutable_record_with_header().is_consistent());

        let mut h = HashMap::new();
        h.insert("first".to_string(), 0);
        h.insert("second".to_string(), 1);
        h.insert("third".to_string(), 2);
        h.insert("fourth".to_string(), 4);
        let r = CSVRecord::new_immutable(values(), Some(Rc::new(h)), None, 0, -1);
        assert!(!r.is_consistent());
    }

    // ---- is_mapped / is_set ----

    #[test]
    fn test_is_mapped() {
        let r_no_hdr = immutable_record();
        let r = immutable_record_with_header();
        assert!(!r_no_hdr.is_mapped("first"));
        assert!(r.is_mapped("first"));
        assert!(!r.is_mapped("fourth"));
    }

    #[test]
    fn test_is_set() {
        let r_no_hdr = immutable_record();
        let r = immutable_record_with_header();
        assert!(!r_no_hdr.is_set("first"));
        assert!(r.is_set("first"));
        assert!(!r.is_set("fourth"));
    }

    // ---- comment ----

    #[test]
    fn test_comment() {
        let r = CSVRecord::new_immutable(values(), None, Some("hi".to_string()), 0, -1);
        assert!(r.has_comment());
        assert_eq!(r.get_comment(), Some("hi"));

        let r2 = immutable_record();
        assert!(!r2.has_comment());
        assert_eq!(r2.get_comment(), None);
    }

    // ---- record_number / character_position ----

    #[test]
    fn test_record_number() {
        let r = CSVRecord::new_immutable(values(), None, None, 42, 100);
        assert_eq!(r.get_record_number(), 42);
        assert_eq!(r.get_character_position(), 100);
    }

    // ---- to_map ----

    #[test]
    fn test_to_map() {
        let r = immutable_record_with_header();
        let map = r.to_map();
        assert_eq!(map.get("first"), Some(&"A".to_string()));
        assert_eq!(map.get("second"), Some(&"B".to_string()));
        assert_eq!(map.get("third"), Some(&"C".to_string()));
        assert_eq!(map.get("fourth"), None);
    }

    #[test]
    fn test_to_map_no_header() {
        let r = immutable_record();
        let map = r.to_map();
        assert!(map.is_empty());
    }

    #[test]
    fn test_to_map_short_record() {
        // header has more entries than values - only in-bounds entries appear
        let mut h = HashMap::new();
        h.insert("A".to_string(), 0);
        h.insert("B".to_string(), 1);
        h.insert("C".to_string(), 2);
        let r = CSVRecord::new_immutable(
            vec!["a".to_string(), "b".to_string()],
            Some(Rc::new(h)),
            None,
            0,
            -1,
        );
        let map = r.to_map();
        assert!(map.contains_key("A"));
        assert!(map.contains_key("B"));
        assert!(!map.contains_key("C"));
    }

    // ---- iterator ----

    #[test]
    fn test_iterator() {
        let r = immutable_record();
        let collected: Vec<&str> = r.iter().collect();
        assert_eq!(collected, vec!["A", "B", "C"]);
    }

    // ---- isMutable / immutable / mutable ----

    #[test]
    fn test_is_mutable_immutable_record() {
        assert!(!immutable_record().is_mutable());
        assert!(!immutable_record_with_header().is_mutable());
    }

    #[test]
    fn test_is_mutable_mutable_record() {
        assert!(mutable_record().is_mutable());
        assert!(mutable_record_with_header().is_mutable());
    }

    #[test]
    fn test_mutable_from_immutable() {
        let r = immutable_record();
        assert!(!r.is_mutable());
        let m = r.mutable();
        assert!(m.is_mutable());
        // assertNotSame: new object (we consumed r and produced m, values copied)
    }

    #[test]
    fn test_mutable_from_mutable_returns_self() {
        // mutable.mutable() should be self (no copy)
        let r = mutable_record();
        assert!(r.is_mutable());
        let m = r.mutable();
        assert!(m.is_mutable()); // assertSame semantics: same data, no copy
    }

    #[test]
    fn test_immutable_from_immutable_returns_self() {
        // immutable.immutable() returns self (assertSame)
        let r = immutable_record();
        assert!(!r.is_mutable());
        let i = r.immutable();
        assert!(!i.is_mutable());
        // assertSame semantics: no copy
    }

    #[test]
    fn test_immutable_from_mutable() {
        let r = mutable_record();
        assert!(r.is_mutable());
        let i = r.immutable();
        assert!(!i.is_mutable()); // assertNotSame: new frozen copy
    }

    #[test]
    fn test_immutable_then_immutable() {
        let r = immutable_record();
        let i = r.immutable();
        assert!(!i.is_mutable());
        let i2 = i.immutable();
        assert!(!i2.is_mutable()); // assertSame chain
    }

    #[test]
    fn test_immutable_then_mutable() {
        let r = immutable_record();
        let i = r.immutable();
        let m = i.mutable();
        assert!(m.is_mutable()); // assertNotSame
    }

    // ---- withValue (index) ----

    #[test]
    fn test_with_value_at_immutable() {
        let r = immutable_record();
        assert_eq!(r.get_by_index(0), Some("A"));
        // withValue on immutable creates mutable copy
        let r2 = r.with_value_at(0, "X".to_string());
        assert_eq!(r2.get_by_index(0), Some("X"));
        assert!(r2.is_mutable());
        // original r was consumed; we can't check assertNotSame but the values differ
    }

    #[test]
    fn test_with_value_at_mutable() {
        let r = mutable_record();
        // withValue on mutable mutates in place (returns self)
        let r2 = r.with_value_at(0, "X".to_string());
        assert_eq!(r2.get_by_index(0), Some("X"));
        assert!(r2.is_mutable());
    }

    // ---- withValue (name) ----

    #[test]
    fn test_with_value_name_immutable() {
        let r = immutable_record_with_header();
        assert_eq!(r.get_by_name("second").unwrap(), "B");
        let r2 = r.with_value("second", "Y".to_string()).unwrap();
        assert_eq!(r2.get_by_name("second").unwrap(), "Y");
        assert!(r2.is_mutable());
    }

    #[test]
    fn test_with_value_name_mutable() {
        let r = mutable_record_with_header();
        let r2 = r.with_value("second", "Y".to_string()).unwrap();
        assert_eq!(r2.get_by_name("second").unwrap(), "Y");
        assert!(r2.is_mutable());
    }

    // ---- withComment ----

    #[test]
    fn test_with_comment_immutable() {
        let r = immutable_record();
        assert!(!r.has_comment());
        let r2 = r.with_comment(Some("new comment".to_string()));
        assert_eq!(r2.get_comment(), Some("new comment"));
        assert!(r2.is_mutable());
    }

    #[test]
    fn test_with_comment_mutable() {
        let r = mutable_record();
        let r2 = r.with_comment(Some("hello".to_string()));
        assert_eq!(r2.get_comment(), Some("hello"));
        assert!(r2.is_mutable());
    }

    #[test]
    fn test_with_comment_clear() {
        let r = CSVRecord::new_mutable(values(), None, Some("old".to_string()), 0, -1);
        let r2 = r.with_comment(None);
        assert!(!r2.has_comment());
    }
}
