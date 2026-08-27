use std::collections::HashMap;
use std::fmt;
use std::slice;

use crate::error::CsvError;

/// A single CSV record — analog of Java's `CSVRecord`.
///
/// Holds the field values together with optional header-name→index mapping,
/// an optional comment, the 1-based record number, and the character/byte
/// start positions within the source stream.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    /// Field values in column order.
    values: Vec<String>,
    /// Optional mapping from header name to column index (shared, ref-counted).
    header_map: Option<std::sync::Arc<HashMap<String, usize>>>,
    /// 1-based record number.
    record_number: u64,
    /// Character (code-unit) offset of the start of this record in the input.
    character_position: u64,
    /// Byte offset of the start of this record in the input.
    byte_position: u64,
    /// Optional comment attached to this record (comments precede the record).
    comment: Option<String>,
}

impl CsvRecord {
    /// Construct a new `CsvRecord`.
    ///
    /// * `values`             – the field strings; an empty vec is fine.
    /// * `header_map`         – optional Arc-wrapped name→index map from the parser.
    /// * `comment`            – optional comment string collected before this record.
    /// * `record_number`      – 1-based record counter.
    /// * `character_position` – start position in the source measured in chars.
    /// * `byte_position`      – start position in the source measured in bytes.
    pub fn new(
        values: Vec<String>,
        header_map: Option<std::sync::Arc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
        byte_position: u64,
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

    // -----------------------------------------------------------------------
    // Positional accessors
    // -----------------------------------------------------------------------

    /// Returns the value at `index` (0-based).
    ///
    /// Returns `None` when `index` is out of range (mirrors Java's array
    /// bounds, but uses `Option` instead of a panic).
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values.get(index).map(String::as_str)
    }

    /// Returns the value for the column with the given `name`.
    ///
    /// Errors:
    /// * `CsvError::Format` – no header mapping was provided.
    /// * `CsvError::Format` – `name` is not present in the header map.
    /// * `CsvError::Format` – the mapped index is out of range for this record
    ///   (inconsistent record).
    pub fn get_by_name(&self, name: &str) -> Result<&str, CsvError> {
        let map = self.header_map.as_ref().ok_or_else(|| {
            CsvError::Format(
                "No header mapping was specified, the record values can't be accessed by name"
                    .to_string(),
            )
        })?;
        let &index = map.get(name).ok_or_else(|| {
            let keys: Vec<&str> = map.keys().map(String::as_str).collect();
            CsvError::Format(format!(
                "Mapping for {} not found, expected one of {:?}",
                name, keys
            ))
        })?;
        self.values.get(index).map(String::as_str).ok_or_else(|| {
            CsvError::Format(format!(
                "Index for header '{}' is {} but CsvRecord only has {} values!",
                name,
                index,
                self.values.len()
            ))
        })
    }

    // -----------------------------------------------------------------------
    // Metadata accessors
    // -----------------------------------------------------------------------

    /// Returns the byte position of this record in the source stream.
    pub fn get_byte_position(&self) -> u64 {
        self.byte_position
    }

    /// Returns the character position of this record in the source stream.
    pub fn get_character_position(&self) -> u64 {
        self.character_position
    }

    /// Returns the comment for this record, if any.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns the 1-based record number.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns a reference to the header map, if one is attached.
    pub fn get_header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_deref()
    }

    // -----------------------------------------------------------------------
    // Predicate accessors
    // -----------------------------------------------------------------------

    /// Returns `true` if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Returns `true` if the record size equals the header size (or there is
    /// no header), matching Java's `isConsistent()`.
    pub fn is_consistent(&self) -> bool {
        match &self.header_map {
            None => true,
            Some(map) => map.len() == self.values.len(),
        }
    }

    /// Returns `true` if `name` exists in the header map.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.header_map
            .as_ref()
            .map_or(false, |m| m.contains_key(name))
    }

    /// Returns `true` if the column at `index` has a value (i.e. index is
    /// within range).
    pub fn is_set_index(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Returns `true` if `name` is mapped *and* the mapped index is within the
    /// values range.
    pub fn is_set_name(&self, name: &str) -> bool {
        match &self.header_map {
            None => false,
            Some(map) => map.get(name).map_or(false, |&i| i < self.values.len()),
        }
    }

    // -----------------------------------------------------------------------
    // Size
    // -----------------------------------------------------------------------

    /// Returns the number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    // -----------------------------------------------------------------------
    // Bulk conversions
    // -----------------------------------------------------------------------

    /// Returns a `Vec<String>` clone of the record values (Java `toList()`).
    pub fn to_list(&self) -> Vec<String> {
        self.values.clone()
    }

    /// Returns a `LinkedHashMap`-order-preserving `HashMap<String, String>`
    /// of header name → value.  Entries whose mapped index is out of range are
    /// silently skipped (matching Java's `putIn` behaviour).  Returns an empty
    /// map if there is no header mapping.
    pub fn to_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        self.put_in(&mut map);
        map
    }

    /// Inserts all name→value pairs from this record into `map`.
    /// Skips header names whose mapped index exceeds the record length.
    /// Returns `map` unchanged if there is no header mapping (Java's `putIn`).
    pub fn put_in<'a>(&self, map: &'a mut HashMap<String, String>) -> &'a mut HashMap<String, String> {
        if let Some(header_map) = &self.header_map {
            for (key, &index) in header_map.iter() {
                if let Some(value) = self.values.get(index) {
                    map.insert(key.clone(), value.clone());
                }
            }
        }
        map
    }

    /// Returns a slice of the raw values (Java's `values()` — not a copy).
    pub fn values(&self) -> &[String] {
        &self.values
    }

    // -----------------------------------------------------------------------
    // Iterator
    // -----------------------------------------------------------------------

    /// Returns an iterator over `&str` references to each field value.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.values.iter().map(String::as_str)
    }
}

// ---------------------------------------------------------------------------
// IntoIterator — iterate over owned Strings
// ---------------------------------------------------------------------------

impl IntoIterator for CsvRecord {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.into_iter()
    }
}

impl<'a> IntoIterator for &'a CsvRecord {
    type Item = &'a String;
    type IntoIter = slice::Iter<'a, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.iter()
    }
}

// ---------------------------------------------------------------------------
// Display — mirrors Java's toString()
// ---------------------------------------------------------------------------

impl fmt::Display for CsvRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CSVRecord [comment='{}', recordNumber={}, values={:?}]",
            self.comment.as_deref().unwrap_or(""),
            self.record_number,
            self.values,
        )
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn make_header() -> Arc<HashMap<String, usize>> {
        let mut m = HashMap::new();
        m.insert("name".to_string(), 0);
        m.insert("age".to_string(), 1);
        Arc::new(m)
    }

    fn record_with_header() -> CsvRecord {
        CsvRecord::new(
            vec!["Alice".to_string(), "30".to_string()],
            Some(make_header()),
            None,
            1,
            0,
            0,
        )
    }

    #[test]
    fn test_get_by_index() {
        let r = record_with_header();
        assert_eq!(r.get(0), Some("Alice"));
        assert_eq!(r.get(1), Some("30"));
        assert_eq!(r.get(2), None);
    }

    #[test]
    fn test_get_by_name_ok() {
        let r = record_with_header();
        assert_eq!(r.get_by_name("name").unwrap(), "Alice");
        assert_eq!(r.get_by_name("age").unwrap(), "30");
    }

    #[test]
    fn test_get_by_name_unknown() {
        let r = record_with_header();
        assert!(r.get_by_name("missing").is_err());
    }

    #[test]
    fn test_get_by_name_no_header() {
        let r = CsvRecord::new(vec!["x".to_string()], None, None, 1, 0, 0);
        assert!(r.get_by_name("x").is_err());
    }

    #[test]
    fn test_get_by_name_inconsistent() {
        // header maps "name"->0, "age"->1 but record only has 1 value
        let mut m = HashMap::new();
        m.insert("name".to_string(), 0);
        m.insert("age".to_string(), 1);
        let r = CsvRecord::new(
            vec!["Alice".to_string()],
            Some(Arc::new(m)),
            None,
            1,
            0,
            0,
        );
        assert!(r.get_by_name("age").is_err());
    }

    #[test]
    fn test_is_consistent() {
        let r = record_with_header();
        assert!(r.is_consistent());

        let r2 = CsvRecord::new(vec!["x".to_string()], Some(make_header()), None, 1, 0, 0);
        assert!(!r2.is_consistent());
    }

    #[test]
    fn test_is_mapped() {
        let r = record_with_header();
        assert!(r.is_mapped("name"));
        assert!(!r.is_mapped("city"));
    }

    #[test]
    fn test_is_set() {
        let r = record_with_header();
        assert!(r.is_set_index(0));
        assert!(r.is_set_index(1));
        assert!(!r.is_set_index(2));
        assert!(r.is_set_name("name"));
        assert!(r.is_set_name("age"));
        assert!(!r.is_set_name("city"));
    }

    #[test]
    fn test_has_comment() {
        let r = record_with_header();
        assert!(!r.has_comment());
        let r2 = CsvRecord::new(vec![], None, Some("a comment".to_string()), 1, 0, 0);
        assert!(r2.has_comment());
        assert_eq!(r2.get_comment(), Some("a comment"));
    }

    #[test]
    fn test_to_list() {
        let r = record_with_header();
        assert_eq!(r.to_list(), vec!["Alice".to_string(), "30".to_string()]);
    }

    #[test]
    fn test_to_map() {
        let r = record_with_header();
        let m = r.to_map();
        assert_eq!(m.get("name").map(String::as_str), Some("Alice"));
        assert_eq!(m.get("age").map(String::as_str), Some("30"));
    }

    #[test]
    fn test_put_in_no_header() {
        let r = CsvRecord::new(vec!["x".to_string()], None, None, 1, 0, 0);
        let mut m = HashMap::new();
        r.put_in(&mut m);
        assert!(m.is_empty());
    }

    #[test]
    fn test_values() {
        let r = record_with_header();
        assert_eq!(r.values(), &["Alice".to_string(), "30".to_string()]);
    }

    #[test]
    fn test_size() {
        let r = record_with_header();
        assert_eq!(r.size(), 2);
    }

    #[test]
    fn test_iter() {
        let r = record_with_header();
        let v: Vec<&str> = r.iter().collect();
        assert_eq!(v, vec!["Alice", "30"]);
    }

    #[test]
    fn test_into_iter_ref() {
        let r = record_with_header();
        let v: Vec<&String> = (&r).into_iter().collect();
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn test_display() {
        let r = CsvRecord::new(
            vec!["Alice".to_string()],
            None,
            Some("hello".to_string()),
            3,
            10,
            10,
        );
        let s = format!("{}", r);
        assert!(s.contains("comment='hello'"));
        assert!(s.contains("recordNumber=3"));
        assert!(s.contains("Alice"));
    }

    #[test]
    fn test_positions() {
        let r = CsvRecord::new(vec![], None, None, 1, 42, 84);
        assert_eq!(r.get_character_position(), 42);
        assert_eq!(r.get_byte_position(), 84);
        assert_eq!(r.get_record_number(), 1);
    }
}
