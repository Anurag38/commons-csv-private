use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use crate::error::{CsvError, Result};

/// An immutable or mutable CSV record.
/// Values use `Option<String>` where `None` models a null field
/// (equal to the format's null_string).
#[derive(Debug, Clone)]
pub struct CSVRecord {
    pub(crate) values: Vec<Option<String>>,
    /// Arc so that sharing across many records is O(1) atomic ref-count bump.
    pub(crate) mapping: Option<Arc<HashMap<String, usize>>>,
    pub(crate) comment: Option<String>,
    pub(crate) record_number: i64,
    pub(crate) character_position: i64,
    mutable: bool,
}

impl CSVRecord {
    /// Create a new immutable CSVRecord.
    pub fn new(
        values: Vec<Option<String>>,
        mapping: Option<Arc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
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

    /// Create a new mutable CSVRecord.
    pub fn new_mutable(
        values: Vec<Option<String>>,
        mapping: Option<Arc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
    ) -> Self {
        CSVRecord {
            values,
            mapping,
            comment,
            record_number,
            character_position,
            mutable: true,
        }
    }

    /// Get value by 0-based index. Returns None if the field is null.
    /// Panics (array out of bounds) as per Java behaviour — callers that need
    /// checked access should use `get_checked`.
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values[index].as_deref()
    }

    /// Get value by column name.
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>> {
        let mapping = self.mapping.as_ref().ok_or_else(|| CsvError::IllegalState {
            msg: "No header mapping was specified, the record values can't be accessed by name"
                .to_string(),
        })?;
        let idx = self.get_index(name, mapping)?;
        if idx >= self.values.len() {
            return Err(CsvError::IllegalArgument {
                msg: format!(
                    "Index for header '{}' is {} but CSVRecord only has {} values!",
                    name,
                    idx,
                    self.values.len()
                ),
            });
        }
        Ok(self.values[idx].as_deref())
    }

    fn get_index<'a>(&self, name: &str, mapping: &'a Arc<HashMap<String, usize>>) -> Result<usize> {
        mapping.get(name).copied().ok_or_else(|| CsvError::IllegalArgument {
            msg: format!(
                "Mapping for {} not found, expected one of {:?}",
                name,
                mapping.keys().collect::<Vec<_>>()
            ),
        })
    }

    /// Get value by enum (via Display/to_string).
    pub fn get_by_enum<E: fmt::Display>(&self, e: E) -> Result<Option<&str>> {
        self.get_by_name(&e.to_string())
    }

    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    pub fn get_record_number(&self) -> i64 {
        self.record_number
    }

    pub fn get_character_position(&self) -> i64 {
        self.character_position
    }

    /// True if mapping is None or mapping.len() == values.len()
    pub fn is_consistent(&self) -> bool {
        match &self.mapping {
            None => true,
            Some(m) => m.len() == self.values.len(),
        }
    }

    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    pub fn is_mapped(&self, name: &str) -> bool {
        self.mapping.as_ref().map_or(false, |m| m.contains_key(name))
    }

    /// True if the column is mapped AND its index < values.len()
    pub fn is_set(&self, name: &str) -> bool {
        self.mapping
            .as_ref()
            .and_then(|m| m.get(name))
            .map_or(false, |&idx| idx < self.values.len())
    }

    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Build a HashMap of mapped columns to their values (only cols with idx < len).
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let mut map = HashMap::new();
        if let Some(m) = &self.mapping {
            for (k, &idx) in m.as_ref() {
                if idx < self.values.len() {
                    map.insert(k.clone(), self.values[idx].clone());
                }
            }
        }
        map
    }

    /// Iterator over values.
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    pub fn is_mutable(&self) -> bool {
        self.mutable
    }

    /// Return an immutable copy. If already immutable, clone. If mutable, freeze.
    pub fn immutable(&self) -> CSVRecord {
        CSVRecord {
            values: self.values.clone(),
            mapping: self.mapping.clone(),
            comment: self.comment.clone(),
            record_number: self.record_number,
            character_position: self.character_position,
            mutable: false,
        }
    }

    /// Return a mutable version. If already mutable, return clone. If immutable, copy.
    pub fn mutable(&self) -> CSVRecord {
        CSVRecord {
            values: self.values.clone(),
            mapping: self.mapping.clone(),
            comment: self.comment.clone(),
            record_number: self.record_number,
            character_position: self.character_position,
            mutable: true,
        }
    }

    // --- put (package-private in Java, pub(crate) here) ---

    pub(crate) fn put_index(&mut self, index: usize, value: Option<String>) {
        self.values[index] = value;
    }

    pub(crate) fn put_name(&mut self, name: &str, value: Option<String>) -> Result<()> {
        let mapping = self.mapping.as_ref().ok_or_else(|| CsvError::IllegalState {
            msg: "No header mapping was specified, the record values can't be accessed by name"
                .to_string(),
        })?;
        let idx = self.get_index(name, mapping)?;
        self.values[idx] = value;
        Ok(())
    }

    // --- withValue / withComment (immutable returns new; mutable mutates in place) ---

    /// Mutate the indexed value IN PLACE.  Only valid on mutable records.
    /// For immutable records use the free function `with_value_by_index` which returns a new copy.
    pub fn with_value_index(&mut self, index: usize, value: Option<String>) -> &mut Self {
        if !self.mutable {
            panic!("with_value_index called on immutable CSVRecord; use with_value_by_index() for copy semantics");
        }
        self.put_index(index, value);
        self
    }

    /// Mutate the named value IN PLACE.  Only valid on mutable records.
    /// For immutable records use the free function `with_value_by_name` which returns a new copy.
    pub fn with_value_name(&mut self, name: &str, value: Option<String>) -> Result<&mut Self> {
        if !self.mutable {
            panic!("with_value_name called on immutable CSVRecord; use with_value_by_name() for copy semantics");
        }
        self.put_name(name, value)?;
        Ok(self)
    }

    pub fn with_comment_val(&mut self, comment: Option<String>) -> &mut Self {
        self.comment = comment;
        self
    }
}

/// Free functions that mirror Java's withValue / withComment behaviour:
/// - on immutable record → returns a NEW mutable copy with the change applied
/// - on mutable record → applies the change in-place and returns a clone
pub fn with_value_by_index(rec: &CSVRecord, index: usize, value: Option<String>) -> CSVRecord {
    let mut r = rec.mutable();
    r.put_index(index, value);
    r
}

pub fn with_value_by_name(rec: &CSVRecord, name: &str, value: Option<String>) -> Result<CSVRecord> {
    let mut r = rec.mutable();
    r.put_name(name, value)?;
    Ok(r)
}

pub fn with_comment(rec: &CSVRecord, comment: Option<String>) -> CSVRecord {
    let mut r = rec.mutable();
    r.comment = comment;
    r
}

impl fmt::Display for CSVRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Match Java: CSVRecord [comment=.., mapping=.., recordNumber=.., values=[..]]
        let comment_str = match &self.comment {
            Some(c) => c.clone(),
            None => "null".to_string(),
        };
        let mapping_str = match &self.mapping {
            None => "null".to_string(),
            Some(m) => {
                // Java LinkedHashMap prints as {key=val, ...} but we use HashMap
                // so order may vary; use a sorted representation for determinism
                let mut pairs: Vec<_> = m.iter().collect();
                pairs.sort_by_key(|(k, _)| k.as_str());
                let inner: Vec<String> = pairs.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
                format!("{{{}}}", inner.join(", "))
            }
        };
        let values_str: Vec<String> = self.values.iter().map(|v| match v {
            Some(s) => s.clone(),
            None => "null".to_string(),
        }).collect();
        write!(
            f,
            "CSVRecord [comment={}, mapping={}, recordNumber={}, values=[{}]]",
            comment_str,
            mapping_str,
            self.record_number,
            values_str.join(", ")
        )
    }
}

// ---- CSVMutableRecord ----
// In Java this is a package-private subclass. In Rust we expose it as a type alias
// / constructor so the public API matches what lib.rs re-exports.

/// A type alias that creates a mutable CSVRecord.
/// All mutation methods operate in place.
pub struct CSVMutableRecord(pub CSVRecord);

impl CSVMutableRecord {
    pub fn new(
        values: Vec<Option<String>>,
        mapping: Option<Arc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
    ) -> Self {
        CSVMutableRecord(CSVRecord::new_mutable(
            values,
            mapping,
            comment,
            record_number,
            character_position,
        ))
    }

    pub fn with_value_index(&mut self, index: usize, value: Option<String>) -> &mut Self {
        self.0.put_index(index, value);
        self
    }

    pub fn with_value_name(&mut self, name: &str, value: Option<String>) -> Result<&mut Self> {
        self.0.put_name(name, value)?;
        Ok(self)
    }

    pub fn with_comment(&mut self, comment: Option<String>) -> &mut Self {
        self.0.comment = comment;
        self
    }

    pub fn immutable(self) -> CSVRecord {
        self.0.immutable()
    }

    pub fn inner(&self) -> &CSVRecord {
        &self.0
    }

    pub fn inner_mut(&mut self) -> &mut CSVRecord {
        &mut self.0
    }
}

impl std::ops::Deref for CSVMutableRecord {
    type Target = CSVRecord;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for CSVMutableRecord {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

// ---- Unit tests ----

#[cfg(test)]
mod tests {
    use super::*;

    fn make_mapping(pairs: &[(&str, usize)]) -> Option<Arc<HashMap<String, usize>>> {
        let mut m = HashMap::new();
        for (k, v) in pairs {
            m.insert(k.to_string(), *v);
        }
        Some(Arc::new(m))
    }

    fn sv(s: &str) -> Option<String> {
        Some(s.to_string())
    }

    #[test]
    fn test_get_by_name_ok() {
        let rec = CSVRecord::new(
            vec![sv("alice"), sv("30")],
            make_mapping(&[("name", 0), ("age", 1)]),
            None,
            1,
            0,
        );
        assert_eq!(rec.get_by_name("name").unwrap(), Some("alice"));
        assert_eq!(rec.get_by_name("age").unwrap(), Some("30"));
    }

    #[test]
    fn test_get_by_name_no_mapping() {
        let rec = CSVRecord::new(vec![sv("x")], None, None, 1, 0);
        match rec.get_by_name("x") {
            Err(CsvError::IllegalState { msg }) => {
                assert!(msg.contains("No header mapping was specified"));
            }
            other => panic!("expected IllegalState, got {:?}", other),
        }
    }

    #[test]
    fn test_get_by_name_unmapped() {
        let rec = CSVRecord::new(
            vec![sv("x")],
            make_mapping(&[("a", 0)]),
            None,
            1,
            0,
        );
        match rec.get_by_name("z") {
            Err(CsvError::IllegalArgument { msg }) => {
                assert!(msg.contains("Mapping for z not found"));
            }
            other => panic!("expected IllegalArgument, got {:?}", other),
        }
    }

    #[test]
    fn test_get_by_name_index_oob() {
        // mapping claims index 2 but only 1 value
        let rec = CSVRecord::new(
            vec![sv("x")],
            make_mapping(&[("a", 0), ("b", 2)]),
            None,
            1,
            0,
        );
        match rec.get_by_name("b") {
            Err(CsvError::IllegalArgument { msg }) => {
                assert!(msg.contains("Index for header 'b' is 2"));
            }
            other => panic!("expected IllegalArgument, got {:?}", other),
        }
    }

    #[test]
    fn test_to_map() {
        let rec = CSVRecord::new(
            vec![sv("alice"), sv("30")],
            make_mapping(&[("name", 0), ("age", 1)]),
            None,
            1,
            0,
        );
        let map = rec.to_map();
        assert_eq!(map.get("name"), Some(&sv("alice")));
        assert_eq!(map.get("age"), Some(&sv("30")));
    }

    #[test]
    fn test_to_map_no_mapping() {
        let rec = CSVRecord::new(vec![sv("x")], None, None, 1, 0);
        assert!(rec.to_map().is_empty());
    }

    #[test]
    fn test_is_consistent() {
        let rec_no_mapping = CSVRecord::new(vec![sv("a"), sv("b")], None, None, 1, 0);
        assert!(rec_no_mapping.is_consistent());

        let rec_match = CSVRecord::new(
            vec![sv("a"), sv("b")],
            make_mapping(&[("x", 0), ("y", 1)]),
            None,
            1,
            0,
        );
        assert!(rec_match.is_consistent());

        let rec_mismatch = CSVRecord::new(
            vec![sv("a")],
            make_mapping(&[("x", 0), ("y", 1)]),
            None,
            1,
            0,
        );
        assert!(!rec_mismatch.is_consistent());
    }

    #[test]
    fn test_is_set() {
        let rec = CSVRecord::new(
            vec![sv("a")],
            make_mapping(&[("x", 0), ("y", 5)]),
            None,
            1,
            0,
        );
        assert!(rec.is_set("x"));
        assert!(!rec.is_set("y")); // index 5 >= len 1
        assert!(!rec.is_set("z")); // not mapped
    }

    #[test]
    fn test_mutable_in_place() {
        let mut rec = CSVMutableRecord::new(
            vec![sv("old")],
            make_mapping(&[("col", 0)]),
            None,
            1,
            0,
        );
        assert!(rec.is_mutable());
        rec.with_value_index(0, sv("new"));
        assert_eq!(rec.get(0), Some("new"));
    }

    #[test]
    fn test_immutable_copy_unchanged() {
        // with_value_by_index on immutable returns NEW mutable; original unchanged
        let rec = CSVRecord::new(
            vec![sv("original")],
            make_mapping(&[("col", 0)]),
            None,
            1,
            0,
        );
        assert!(!rec.is_mutable());
        let modified = with_value_by_index(&rec, 0, sv("changed"));
        assert_eq!(rec.get(0), Some("original")); // original unchanged
        assert_eq!(modified.get(0), Some("changed"));
        assert!(modified.is_mutable());
    }

    #[test]
    fn test_with_comment_immutable() {
        let rec = CSVRecord::new(vec![sv("x")], None, None, 1, 0);
        let r2 = with_comment(&rec, sv("hello"));
        assert!(rec.get_comment().is_none()); // original unchanged
        assert_eq!(r2.get_comment(), Some("hello"));
    }

    #[test]
    fn test_null_values() {
        let rec = CSVRecord::new(
            vec![None, sv("b")],
            make_mapping(&[("null_col", 0), ("b_col", 1)]),
            None,
            1,
            0,
        );
        assert_eq!(rec.get_by_name("null_col").unwrap(), None);
        assert_eq!(rec.get_by_name("b_col").unwrap(), Some("b"));
    }

    #[test]
    fn test_to_string_format() {
        let rec = CSVRecord::new(
            vec![sv("a"), sv("b")],
            None,
            Some("my comment".to_string()),
            5,
            10,
        );
        let s = rec.to_string();
        assert!(s.starts_with("CSVRecord [comment=my comment"));
        assert!(s.contains("recordNumber=5"));
        assert!(s.contains("values=[a, b]"));
    }

    #[test]
    fn test_mutable_immutable_roundtrip() {
        let imm = CSVRecord::new(vec![sv("v")], None, None, 1, 0);
        let mut_rec = imm.mutable();
        assert!(mut_rec.is_mutable());
        let imm2 = mut_rec.immutable();
        assert!(!imm2.is_mutable());
        assert_eq!(imm2.get(0), Some("v"));
    }
}
