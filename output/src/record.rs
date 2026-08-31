use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use indexmap::IndexMap;

use crate::parser::Headers;

/// A CSV record parsed from a CSV file.
///
/// Ports Java `CSVRecord`. Values are `Option<String>` where `None` represents
/// a null/missing field (Java null) and `Some("")` represents an empty string.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    /// Field values; None = null field, Some("") = empty field.
    values: Vec<Option<String>>,
    /// Shared header map from the originating parser.
    headers: Option<Arc<Headers>>,
    /// Accumulated comment attached to this record.
    comment: Option<String>,
    /// 1-based record number.
    record_number: u64,
    /// Character position of the start of this record in the source.
    character_position: u64,
}

/// Trait implemented by map types that `put_in` can populate.
/// Mirrors Java's `Map<String, String>` bound on `putIn`.
pub trait PutInMap {
    fn put(&mut self, key: String, value: Option<String>);
}

impl PutInMap for HashMap<String, Option<String>> {
    fn put(&mut self, key: String, value: Option<String>) {
        self.insert(key, value);
    }
}

impl PutInMap for IndexMap<String, Option<String>> {
    fn put(&mut self, key: String, value: Option<String>) {
        self.insert(key, value);
    }
}

impl CsvRecord {
    /// Construct a new `CsvRecord`.
    pub fn new(
        values: Vec<Option<String>>,
        headers: Option<Arc<Headers>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
    ) -> Self {
        Self {
            values,
            headers,
            comment,
            record_number,
            character_position,
        }
    }

    // -----------------------------------------------------------------------
    // Field accessors
    // -----------------------------------------------------------------------

    /// Returns the value at the given 0-based index, or `None` if the field
    /// was null.
    ///
    /// Panics if the index is out of bounds (mirrors Java `values[i]`).
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values[index].as_deref()
    }

    /// Returns the value for the named column.
    ///
    /// # Errors
    /// - `IllegalStateError` if no header mapping is available.
    /// - `IllegalArgumentError` if the name is not mapped or the record is
    ///   inconsistent with the mapping.
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvRecordError> {
        let headers = self
            .headers
            .as_ref()
            .ok_or(CsvRecordError::NoHeaderMapping)?;
        let index = headers
            .name_to_index
            .get(name)
            .copied()
            .ok_or_else(|| CsvRecordError::NameNotMapped {
                name: name.to_owned(),
                available: headers.name_to_index.keys().cloned().collect(),
            })?;
        if index >= self.values.len() {
            return Err(CsvRecordError::IndexOutOfRange {
                name: name.to_owned(),
                index,
                len: self.values.len(),
            });
        }
        Ok(self.values[index].as_deref())
    }

    /// Returns the value for the column whose name matches `e.name()`.
    pub fn get_by_enum<E: AsRef<str>>(&self, e: E) -> Result<Option<&str>, CsvRecordError> {
        self.get_by_name(e.as_ref())
    }

    /// Number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    // -----------------------------------------------------------------------
    // Presence checks
    // -----------------------------------------------------------------------

    /// Returns `true` if the 0-based `index` is within the record bounds.
    pub fn is_set_index(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Returns `true` if the column `name` is mapped **and** its index falls
    /// within this record.
    pub fn is_set_name(&self, name: &str) -> bool {
        self.is_mapped(name)
            && self
                .headers
                .as_ref()
                .and_then(|h| h.name_to_index.get(name).copied())
                .map(|idx| idx < self.values.len())
                .unwrap_or(false)
    }

    /// Returns `true` if `name` has a mapping in the header.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.headers
            .as_ref()
            .map(|h| h.name_to_index.contains_key(name))
            .unwrap_or(false)
    }

    /// Returns `true` if the record size equals the header size (or there is
    /// no header mapping).
    pub fn is_consistent(&self) -> bool {
        match &self.headers {
            None => true,
            Some(h) => h.name_to_index.len() == self.values.len(),
        }
    }

    // -----------------------------------------------------------------------
    // Comment / position
    // -----------------------------------------------------------------------

    /// Returns the comment for this record, if any.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns `true` if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Returns the 1-based record number.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the character position of the start of this record.
    pub fn get_character_position(&self) -> u64 {
        self.character_position
    }

    // -----------------------------------------------------------------------
    // Conversion helpers
    // -----------------------------------------------------------------------

    /// Returns a new `Vec` of the record values (cloned).
    pub fn to_list(&self) -> Vec<Option<String>> {
        self.values.clone()
    }

    /// Returns an iterator over the values.
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    /// Inserts all header→value pairs into `map` (header order, last
    /// occurrence wins — mirrors Java `putIn(M map)`).
    ///
    /// Only entries whose column index falls within the record are inserted.
    /// The map is returned unchanged if no header mapping exists.
    /// Generic over any map that accepts `(String, Option<String>)` entries.
    pub fn put_in<M>(&self, map: &mut M)
    where
        M: PutInMap,
    {
        if let Some(headers) = &self.headers {
            // Iterate in header-name order so insertion order is preserved.
            for name in &headers.names {
                if let Some(&idx) = headers.name_to_index.get(name.as_str()) {
                    if idx < self.values.len() {
                        map.put(name.clone(), self.values[idx].clone());
                    }
                }
            }
        }
    }

    /// Returns a new `IndexMap` preserving header insertion order (equivalent
    /// to Java `toMap()` which returns `LinkedHashMap`). Last-occurrence-wins
    /// semantics are preserved because `put_in` iterates `headers.names` in
    /// order and later entries overwrite earlier ones.
    pub fn to_map(&self) -> IndexMap<String, Option<String>> {
        let mut map = IndexMap::new();
        self.put_in(&mut map);
        map
    }

    /// Returns a reference to the raw values slice.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }
}

// ---------------------------------------------------------------------------
// Display
// ---------------------------------------------------------------------------

impl fmt::Display for CsvRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Java: "CSVRecord [comment='..', recordNumber=.., values=[..]]"
        let comment_str = self
            .comment
            .as_deref()
            .map(|c| format!("'{c}'"))
            .unwrap_or_else(|| "null".to_owned());
        // Build values representation matching Arrays.toString: [v1, v2, ...]
        let vals: Vec<String> = self
            .values
            .iter()
            .map(|v| v.as_deref().unwrap_or("null").to_owned())
            .collect();
        write!(
            f,
            "CSVRecord [comment={comment_str}, recordNumber={}, values=[{}]]",
            self.record_number,
            vals.join(", ")
        )
    }
}

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

/// Errors returned by name-based field access on `CsvRecord`.
#[derive(Debug)]
pub enum CsvRecordError {
    /// No header mapping is available (IllegalStateException in Java).
    NoHeaderMapping,
    /// The requested name has no mapping (IllegalArgumentException in Java).
    NameNotMapped {
        name: String,
        available: Vec<String>,
    },
    /// The mapped index exceeds the record length (IllegalArgumentException).
    IndexOutOfRange {
        name: String,
        index: usize,
        len: usize,
    },
}

impl fmt::Display for CsvRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvRecordError::NoHeaderMapping => write!(
                f,
                "No header mapping was specified, the record values can't be accessed by name"
            ),
            CsvRecordError::NameNotMapped { name, available } => write!(
                f,
                "Mapping for {name} not found, expected one of {available:?}"
            ),
            CsvRecordError::IndexOutOfRange { name, index, len } => write!(
                f,
                "Index for header '{name}' is {index} but CSVRecord only has {len} values!"
            ),
        }
    }
}

impl std::error::Error for CsvRecordError {}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use indexmap::IndexMap;

    fn make_headers(names: &[&str]) -> Arc<Headers> {
        let name_to_index: HashMap<String, usize> = names
            .iter()
            .enumerate()
            .map(|(i, &n)| (n.to_owned(), i))
            .collect();
        Arc::new(Headers {
            name_to_index,
            names: names.iter().map(|s| s.to_string()).collect(),
        })
    }

    fn make_record(values: Vec<Option<String>>, headers: Option<Arc<Headers>>) -> CsvRecord {
        CsvRecord::new(values, headers, None, 1, 0)
    }

    #[test]
    fn test_get_by_index() {
        let rec = make_record(
            vec![Some("a".into()), None, Some("".into())],
            None,
        );
        assert_eq!(rec.get(0), Some("a"));
        assert_eq!(rec.get(1), None);
        assert_eq!(rec.get(2), Some(""));
    }

    #[test]
    fn test_get_by_name() {
        let h = make_headers(&["x", "y"]);
        let rec = make_record(vec![Some("hello".into()), Some("world".into())], Some(h));
        assert_eq!(rec.get_by_name("x").unwrap(), Some("hello"));
        assert_eq!(rec.get_by_name("y").unwrap(), Some("world"));
    }

    #[test]
    fn test_get_by_name_no_headers() {
        let rec = make_record(vec![Some("v".into())], None);
        assert!(matches!(
            rec.get_by_name("x"),
            Err(CsvRecordError::NoHeaderMapping)
        ));
    }

    #[test]
    fn test_get_by_name_not_mapped() {
        let h = make_headers(&["a"]);
        let rec = make_record(vec![Some("1".into())], Some(h));
        assert!(matches!(
            rec.get_by_name("z"),
            Err(CsvRecordError::NameNotMapped { .. })
        ));
    }

    #[test]
    fn test_size() {
        let rec = make_record(vec![Some("a".into()), None], None);
        assert_eq!(rec.size(), 2);
    }

    #[test]
    fn test_is_set_index() {
        let rec = make_record(vec![Some("a".into())], None);
        assert!(rec.is_set_index(0));
        assert!(!rec.is_set_index(1));
    }

    #[test]
    fn test_is_set_name() {
        let h = make_headers(&["a", "b"]);
        let rec = make_record(vec![Some("1".into())], Some(h));
        assert!(rec.is_set_name("a"));
        assert!(!rec.is_set_name("b")); // index 1 >= len 1
    }

    #[test]
    fn test_is_mapped() {
        let h = make_headers(&["a"]);
        let rec = make_record(vec![Some("v".into())], Some(h));
        assert!(rec.is_mapped("a"));
        assert!(!rec.is_mapped("b"));
    }

    #[test]
    fn test_is_consistent() {
        let h = make_headers(&["a", "b"]);
        let rec_ok = make_record(vec![Some("1".into()), Some("2".into())], Some(h.clone()));
        assert!(rec_ok.is_consistent());
        let rec_bad = make_record(vec![Some("1".into())], Some(h));
        assert!(!rec_bad.is_consistent());
    }

    #[test]
    fn test_null_vs_empty() {
        let h = make_headers(&["null_field", "empty_field"]);
        let rec = make_record(vec![None, Some("".into())], Some(h));
        assert_eq!(rec.get_by_name("null_field").unwrap(), None);
        assert_eq!(rec.get_by_name("empty_field").unwrap(), Some(""));
    }

    #[test]
    fn test_to_map_order_and_last_occurrence() {
        // Duplicate headers: last occurrence wins (Java LinkedHashMap.put replaces).
        let names: Vec<String> = vec!["a".into(), "b".into(), "a".into()];
        let mut name_to_index: HashMap<String, usize> = HashMap::new();
        // Simulate last-occurrence-wins by iterating forward (later entries overwrite)
        for (i, n) in names.iter().enumerate() {
            name_to_index.insert(n.clone(), i);
        }
        let h = Arc::new(Headers {
            name_to_index,
            names: names.clone(),
        });
        let rec = make_record(
            vec![Some("first_a".into()), Some("b_val".into()), Some("last_a".into())],
            Some(h),
        );
        let map = rec.to_map();
        // "a" should map to index 2 (last), value "last_a"
        assert_eq!(map.get("a").and_then(|v| v.as_deref()), Some("last_a"));
        assert_eq!(map.get("b").and_then(|v| v.as_deref()), Some("b_val"));
        // IndexMap preserves insertion order: keys should appear as a, b (a appears once after last-occurrence-wins)
        let keys: Vec<&str> = map.keys().map(String::as_str).collect();
        assert!(keys.contains(&"a") && keys.contains(&"b"));
    }

    #[test]
    fn test_put_in_indexmap_ordered() {
        let h = make_headers(&["x", "y", "z"]);
        let rec = make_record(
            vec![Some("1".into()), Some("2".into()), Some("3".into())],
            Some(h),
        );
        let mut map: IndexMap<String, Option<String>> = IndexMap::new();
        rec.put_in(&mut map);
        let keys: Vec<&str> = map.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["x", "y", "z"]);
    }

    #[test]
    fn test_put_in_hashmap() {
        let h = make_headers(&["a", "b"]);
        let rec = make_record(vec![Some("1".into()), Some("2".into())], Some(h));
        let mut map: HashMap<String, Option<String>> = HashMap::new();
        rec.put_in(&mut map);
        assert_eq!(map.get("a").and_then(|v| v.as_deref()), Some("1"));
        assert_eq!(map.get("b").and_then(|v| v.as_deref()), Some("2"));
    }

    #[test]
    fn test_comment() {
        let rec = CsvRecord::new(vec![], None, Some("my comment".into()), 1, 0);
        assert!(rec.has_comment());
        assert_eq!(rec.get_comment(), Some("my comment"));
    }

    #[test]
    fn test_no_comment() {
        let rec = make_record(vec![], None);
        assert!(!rec.has_comment());
        assert_eq!(rec.get_comment(), None);
    }

    #[test]
    fn test_display() {
        let rec = CsvRecord::new(
            vec![Some("a".into()), None],
            None,
            Some("c".into()),
            3,
            10,
        );
        let s = format!("{rec}");
        assert!(s.starts_with("CSVRecord [comment='c', recordNumber=3, values=[a, null]]"));
    }

    #[test]
    fn test_iter() {
        let rec = make_record(vec![Some("x".into()), None, Some("y".into())], None);
        let vals: Vec<Option<&str>> = rec.iter().collect();
        assert_eq!(vals, vec![Some("x"), None, Some("y")]);
    }

    #[test]
    fn test_record_number_and_position() {
        let rec = CsvRecord::new(vec![], None, None, 42, 100);
        assert_eq!(rec.get_record_number(), 42);
        assert_eq!(rec.get_character_position(), 100);
    }
}
