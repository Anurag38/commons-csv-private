use std::collections::HashMap;
use std::sync::Arc;

use crate::error::{CsvError, CsvResult};

/// A single CSV record, providing named and indexed access.
/// Ported from CSVRecord.java.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    pub(crate) values: Vec<Option<String>>,
    pub(crate) header_map: Option<Arc<HashMap<String, usize>>>,
    pub(crate) comment: Option<String>,
    pub(crate) record_number: i64,
    pub(crate) character_position: i64,
}

impl CsvRecord {
    pub(crate) fn new(
        values: Vec<Option<String>>,
        header_map: Option<Arc<HashMap<String, usize>>>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
    ) -> Self {
        CsvRecord {
            values,
            header_map,
            comment,
            record_number,
            character_position,
        }
    }

    /// Get the value at the given 0-based index.
    /// Returns the value (which may be None for null-string fields).
    /// Panics if index is out of bounds (mirrors Java ArrayIndexOutOfBoundsException).
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values[index].as_deref()
    }

    /// Get the value by name.
    /// Returns Err(IllegalState) if no header map, Err(IllegalArgument) if name not mapped
    /// or index out of range.
    pub fn get_by_name(&self, name: &str) -> CsvResult<Option<&str>> {
        let header_map = self.header_map.as_ref().ok_or_else(|| {
            CsvError::IllegalState(
                "No header mapping was specified, the record values can't be accessed by name"
                    .to_string(),
            )
        })?;
        let index = header_map.get(name).ok_or_else(|| {
            let keys: Vec<&str> = header_map.keys().map(|s| s.as_str()).collect();
            CsvError::IllegalArgument(format!(
                "Mapping for {} not found, expected one of {:?}",
                name, keys
            ))
        })?;
        if *index >= self.values.len() {
            return Err(CsvError::IllegalArgument(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                index,
                self.values.len()
            )));
        }
        Ok(self.values[*index].as_deref())
    }

    /// Number of fields in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns the comment for this record, if any.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns true if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Returns the 1-based record number.
    pub fn record_number(&self) -> i64 {
        self.record_number
    }

    /// Returns the character offset in the source where this record started.
    pub fn character_position(&self) -> i64 {
        self.character_position
    }

    /// Returns true if the header map matches the number of values (or no header).
    pub fn is_consistent(&self) -> bool {
        match &self.header_map {
            None => true,
            Some(map) => map.len() == self.values.len(),
        }
    }

    /// Returns true if the named column is mapped in the header.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.header_map
            .as_ref()
            .map(|m| m.contains_key(name))
            .unwrap_or(false)
    }

    /// Returns true if the given index is within the range of this record.
    pub fn is_set(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Returns true if the named column is mapped and its index is within range.
    pub fn is_set_by_name(&self, name: &str) -> bool {
        match &self.header_map {
            None => false,
            Some(map) => match map.get(name) {
                None => false,
                Some(&idx) => idx < self.values.len(),
            },
        }
    }

    /// Convert this record to a Vec of optional strings (clone).
    pub fn to_list(&self) -> Vec<Option<String>> {
        self.values.clone()
    }

    /// Puts all mapped values (name -> value) into the provided map.
    /// Only entries whose index is in range are included. Last-occurrence index wins
    /// (the header_map stores last-occurrence index, matching Java's putIn semantics).
    /// Returns a mutable reference to the map (mirrors Java's `<M extends Map> M putIn(M map)`).
    pub fn put_in<'a>(&self, map: &'a mut HashMap<String, Option<String>>) -> &'a mut HashMap<String, Option<String>> {
        if let Some(header_map) = &self.header_map {
            for (key, &idx) in header_map.iter() {
                if idx < self.values.len() {
                    map.insert(key.clone(), self.values[idx].clone());
                }
            }
        }
        map
    }

    /// Convert this record to a map of name → value.
    /// Only entries whose index is in range are included. Last occurrence wins
    /// (Java's putIn semantics — the header_map already stores last-occurrence index).
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let mut map = HashMap::new();
        self.put_in(&mut map);
        map
    }

    /// Returns a slice of the raw (possibly-null) values.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }

    /// Returns an iterator over the values as Option<&str>.
    /// None represents a null/missing value (null_string match), matching Java's iterator()
    /// which yields null String entries.
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;

    fn make_header(pairs: &[(&str, usize)]) -> Option<Arc<HashMap<String, usize>>> {
        Some(Arc::new(pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()))
    }

    fn make_record(values: &[Option<&str>]) -> CsvRecord {
        CsvRecord::new(
            values.iter().map(|v| v.map(|s| s.to_string())).collect(),
            None,
            None,
            1,
            0,
        )
    }

    fn make_record_with_header(values: &[Option<&str>], header: &[(&str, usize)]) -> CsvRecord {
        CsvRecord::new(
            values.iter().map(|v| v.map(|s| s.to_string())).collect(),
            make_header(header),
            None,
            1,
            0,
        )
    }

    #[test]
    fn test_get_by_index() {
        let r = make_record(&[Some("a"), Some("b"), None]);
        assert_eq!(r.get(0), Some("a"));
        assert_eq!(r.get(1), Some("b"));
        assert_eq!(r.get(2), None);
    }

    #[test]
    #[should_panic]
    fn test_get_out_of_bounds_panics() {
        let r = make_record(&[Some("a")]);
        let _ = r.get(5);
    }

    #[test]
    fn test_get_by_name_ok() {
        let r = make_record_with_header(
            &[Some("hello"), Some("world")],
            &[("foo", 0), ("bar", 1)],
        );
        assert_eq!(r.get_by_name("foo").unwrap(), Some("hello"));
        assert_eq!(r.get_by_name("bar").unwrap(), Some("world"));
    }

    #[test]
    fn test_get_by_name_no_header() {
        let r = make_record(&[Some("a")]);
        assert!(matches!(r.get_by_name("x"), Err(CsvError::IllegalState(_))));
    }

    #[test]
    fn test_get_by_name_not_mapped() {
        let r = make_record_with_header(&[Some("a")], &[("foo", 0)]);
        assert!(matches!(r.get_by_name("bar"), Err(CsvError::IllegalArgument(_))));
    }

    #[test]
    fn test_get_by_name_index_out_of_range() {
        let r = make_record_with_header(&[Some("a")], &[("foo", 0), ("bar", 5)]);
        assert!(matches!(r.get_by_name("bar"), Err(CsvError::IllegalArgument(_))));
    }

    #[test]
    fn test_size() {
        let r = make_record(&[Some("a"), Some("b"), Some("c")]);
        assert_eq!(r.size(), 3);
    }

    #[test]
    fn test_comment() {
        let r = CsvRecord::new(vec![], None, Some("my comment".to_string()), 1, 0);
        assert_eq!(r.comment(), Some("my comment"));
        assert!(r.has_comment());

        let r2 = CsvRecord::new(vec![], None, None, 1, 0);
        assert_eq!(r2.comment(), None);
        assert!(!r2.has_comment());
    }

    #[test]
    fn test_record_number() {
        let r = CsvRecord::new(vec![], None, None, 42, 0);
        assert_eq!(r.record_number(), 42);
    }

    #[test]
    fn test_character_position() {
        let r = CsvRecord::new(vec![], None, None, 1, 99);
        assert_eq!(r.character_position(), 99);
    }

    #[test]
    fn test_is_consistent() {
        // No header: always consistent
        let r = make_record(&[Some("a"), Some("b")]);
        assert!(r.is_consistent());

        // Header matches
        let r2 = make_record_with_header(&[Some("a"), Some("b")], &[("x", 0), ("y", 1)]);
        assert!(r2.is_consistent());

        // Header doesn't match
        let r3 = make_record_with_header(&[Some("a")], &[("x", 0), ("y", 1)]);
        assert!(!r3.is_consistent());
    }

    #[test]
    fn test_is_mapped() {
        let r = make_record_with_header(&[Some("a")], &[("foo", 0)]);
        assert!(r.is_mapped("foo"));
        assert!(!r.is_mapped("bar"));

        let r2 = make_record(&[Some("a")]);
        assert!(!r2.is_mapped("foo"));
    }

    #[test]
    fn test_is_set_index() {
        let r = make_record(&[Some("a"), Some("b")]);
        assert!(r.is_set(0));
        assert!(r.is_set(1));
        assert!(!r.is_set(2));
    }

    #[test]
    fn test_is_set_by_name() {
        let r = make_record_with_header(&[Some("a"), Some("b")], &[("foo", 0), ("bar", 1), ("baz", 9)]);
        assert!(r.is_set_by_name("foo"));
        assert!(r.is_set_by_name("bar"));
        assert!(!r.is_set_by_name("baz")); // index out of range
        assert!(!r.is_set_by_name("none")); // not mapped

        let r2 = make_record(&[Some("a")]);
        assert!(!r2.is_set_by_name("foo"));
    }

    #[test]
    fn test_to_list() {
        let r = make_record(&[Some("a"), None, Some("c")]);
        let l = r.to_list();
        assert_eq!(l, vec![Some("a".to_string()), None, Some("c".to_string())]);
    }

    #[test]
    fn test_to_map() {
        let r = make_record_with_header(
            &[Some("v0"), Some("v1"), Some("v2")],
            &[("a", 0), ("b", 1), ("c", 2)],
        );
        let m = r.to_map();
        assert_eq!(m.get("a"), Some(&Some("v0".to_string())));
        assert_eq!(m.get("b"), Some(&Some("v1".to_string())));
        assert_eq!(m.get("c"), Some(&Some("v2".to_string())));
    }

    #[test]
    fn test_to_map_no_header() {
        let r = make_record(&[Some("a"), Some("b")]);
        assert!(r.to_map().is_empty());
    }

    #[test]
    fn test_put_in() {
        let r = make_record_with_header(
            &[Some("v0"), Some("v1")],
            &[("a", 0), ("b", 1)],
        );
        let mut map = HashMap::new();
        r.put_in(&mut map);
        assert_eq!(map.get("a"), Some(&Some("v0".to_string())));
        assert_eq!(map.get("b"), Some(&Some("v1".to_string())));
    }

    #[test]
    fn test_put_in_returns_map() {
        let r = make_record_with_header(&[Some("x")], &[("k", 0)]);
        let mut map = HashMap::new();
        let result = r.put_in(&mut map);
        assert_eq!(result.get("k"), Some(&Some("x".to_string())));
    }

    #[test]
    fn test_values() {
        let r = make_record(&[Some("x"), None]);
        assert_eq!(r.values(), &[Some("x".to_string()), None]);
    }

    #[test]
    fn test_iter_preserves_none() {
        let r = make_record(&[Some("a"), None, Some("c")]);
        let v: Vec<Option<&str>> = r.iter().collect();
        assert_eq!(v, vec![Some("a"), None, Some("c")]);
    }

    #[test]
    fn test_null_value() {
        let r = make_record_with_header(&[None], &[("key", 0)]);
        assert_eq!(r.get_by_name("key").unwrap(), None);
        assert_eq!(r.get(0), None);
    }

    #[test]
    fn test_arc_header_shared() {
        let header = Arc::new(
            vec![("a".to_string(), 0usize), ("b".to_string(), 1usize)]
                .into_iter()
                .collect::<HashMap<_, _>>(),
        );
        let r1 = CsvRecord::new(
            vec![Some("x".to_string()), Some("y".to_string())],
            Some(Arc::clone(&header)),
            None,
            1,
            0,
        );
        let r2 = CsvRecord::new(
            vec![Some("p".to_string()), Some("q".to_string())],
            Some(Arc::clone(&header)),
            None,
            2,
            0,
        );
        // Both records share same Arc — pointer equality
        assert!(Arc::ptr_eq(
            r1.header_map.as_ref().unwrap(),
            r2.header_map.as_ref().unwrap()
        ));
    }
}
