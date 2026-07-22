use std::collections::HashMap;

/// A CSV record parsed from a CSV file.
#[derive(Debug, Clone)]
pub struct CSVRecord {
    pub values: Vec<Option<String>>,
    pub mapping: HashMap<String, usize>,
    pub comment: Option<String>,
    pub record_number: i64,
    pub character_position: i64,
}

impl CSVRecord {
    pub fn new(
        values: Vec<Option<String>>,
        mapping: HashMap<String, usize>,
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
        }
    }

    /// Returns a value by index. Returns None if the value at that index is null.
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values.get(index)?.as_deref()
    }

    /// Returns a value by column name.
    ///
    /// # Errors
    /// Panics if no header mapping was provided or if the name is not mapped.
    pub fn get_by_name(&self, name: &str) -> Option<&str> {
        if self.mapping.is_empty() {
            panic!("No header mapping was specified, the record values can't be accessed by name");
        }
        let idx = self.get_index(name);
        self.values.get(idx)?.as_deref()
    }

    /// Returns a value by enum variant name (using the variant's string representation).
    pub fn get_by_enum(&self, name: &str) -> Option<&str> {
        self.get_by_name(name)
    }

    fn get_index(&self, name: &str) -> usize {
        match self.mapping.get(name) {
            Some(&idx) => idx,
            None => panic!(
                "Mapping for {} not found, expected one of {:?}",
                name,
                self.mapping.keys().collect::<Vec<_>>()
            ),
        }
    }

    /// Returns the number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Checks whether a given column is mapped.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.mapping.contains_key(name)
    }

    /// Checks whether a given column is mapped and has a value within range.
    pub fn is_set(&self, name: &str) -> bool {
        if let Some(&idx) = self.mapping.get(name) {
            idx < self.values.len()
        } else {
            false
        }
    }

    /// Returns whether the record size matches the header size.
    pub fn is_consistent(&self) -> bool {
        self.mapping.is_empty() || self.mapping.len() == self.values.len()
    }

    /// Converts this record into a HashMap of column name to value.
    /// Only columns that are within range are included.
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let mut map = HashMap::with_capacity(self.values.len());
        self.put_in(&mut map);
        map
    }

    /// Puts all values of this record into the given map.
    pub fn put_in(&self, map: &mut HashMap<String, Option<String>>) {
        for (key, &col) in &self.mapping {
            if col < self.values.len() {
                map.insert(key.clone(), self.values[col].clone());
            }
        }
    }

    /// Returns a list of the raw Option<String> values.
    pub fn to_list(&self) -> Vec<Option<String>> {
        self.values.clone()
    }

    /// Returns a slice of the raw Option<String> values.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }

    /// Returns the comment for this record, if any.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns the record number.
    pub fn get_record_number(&self) -> i64 {
        self.record_number
    }

    /// Returns the character position of this record in the source stream.
    pub fn get_character_position(&self) -> i64 {
        self.character_position
    }
}

/// Iterator over the &str values of a CSVRecord.
pub struct CSVRecordIter<'a> {
    values: &'a [Option<String>],
    index: usize,
}

impl<'a> Iterator for CSVRecordIter<'a> {
    type Item = Option<&'a str>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index < self.values.len() {
            let v = self.values[self.index].as_deref();
            self.index += 1;
            Some(v)
        } else {
            None
        }
    }
}

impl<'a> IntoIterator for &'a CSVRecord {
    type Item = Option<&'a str>;
    type IntoIter = CSVRecordIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        CSVRecordIter {
            values: &self.values,
            index: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_record(
        values: Vec<Option<&str>>,
        headers: &[&str],
    ) -> CSVRecord {
        let vals: Vec<Option<String>> = values.iter().map(|v| v.map(String::from)).collect();
        let mut mapping = HashMap::new();
        for (i, h) in headers.iter().enumerate() {
            mapping.insert(h.to_string(), i);
        }
        CSVRecord::new(vals, mapping, None, 1, 0)
    }

    #[test]
    fn test_get_by_index() {
        let r = make_record(vec![Some("a"), Some("b"), None], &["x", "y", "z"]);
        assert_eq!(r.get(0), Some("a"));
        assert_eq!(r.get(1), Some("b"));
        assert_eq!(r.get(2), None);
        assert_eq!(r.get(10), None);
    }

    #[test]
    fn test_get_by_name() {
        let r = make_record(vec![Some("hello"), Some("world")], &["first", "second"]);
        assert_eq!(r.get_by_name("first"), Some("hello"));
        assert_eq!(r.get_by_name("second"), Some("world"));
    }

    #[test]
    fn test_get_by_enum() {
        let r = make_record(vec![Some("val")], &["Col"]);
        assert_eq!(r.get_by_enum("Col"), Some("val"));
    }

    #[test]
    #[should_panic(expected = "Mapping for missing not found")]
    fn test_get_by_name_missing() {
        let r = make_record(vec![Some("a")], &["x"]);
        r.get_by_name("missing");
    }

    #[test]
    #[should_panic(expected = "No header mapping was specified")]
    fn test_get_by_name_no_mapping() {
        let r = CSVRecord::new(vec![Some("a".into())], HashMap::new(), None, 1, 0);
        r.get_by_name("x");
    }

    #[test]
    fn test_size() {
        let r = make_record(vec![Some("a"), None, Some("c")], &["x", "y", "z"]);
        assert_eq!(r.size(), 3);
    }

    #[test]
    fn test_is_mapped() {
        let r = make_record(vec![Some("a")], &["x"]);
        assert!(r.is_mapped("x"));
        assert!(!r.is_mapped("y"));
    }

    #[test]
    fn test_is_set() {
        let r = make_record(vec![Some("a"), Some("b")], &["x", "y", "z"]);
        assert!(r.is_set("x"));
        assert!(r.is_set("y"));
        assert!(!r.is_set("z")); // mapped but out of range
        assert!(!r.is_set("w")); // not mapped
    }

    #[test]
    fn test_is_consistent() {
        let r = make_record(vec![Some("a"), Some("b")], &["x", "y"]);
        assert!(r.is_consistent());

        let r2 = make_record(vec![Some("a")], &["x", "y"]);
        assert!(!r2.is_consistent());
    }

    #[test]
    fn test_to_map() {
        let r = make_record(vec![Some("a"), Some("b")], &["x", "y"]);
        let m = r.to_map();
        assert_eq!(m.get("x"), Some(&Some("a".to_string())));
        assert_eq!(m.get("y"), Some(&Some("b".to_string())));
    }

    #[test]
    fn test_to_map_null_value() {
        let r = make_record(vec![Some("a"), None], &["x", "y"]);
        let m = r.to_map();
        assert_eq!(m.get("x"), Some(&Some("a".to_string())));
        assert_eq!(m.get("y"), Some(&None));
    }

    #[test]
    fn test_to_list() {
        let r = make_record(vec![Some("a"), None, Some("c")], &[]);
        let list = r.to_list();
        assert_eq!(list, vec![Some("a".to_string()), None, Some("c".to_string())]);
    }

    #[test]
    fn test_values() {
        let r = make_record(vec![Some("x"), Some("y")], &[]);
        assert_eq!(r.values().len(), 2);
    }

    #[test]
    fn test_get_comment() {
        let r = CSVRecord::new(vec![], HashMap::new(), Some("my comment".into()), 1, 0);
        assert_eq!(r.get_comment(), Some("my comment"));
    }

    #[test]
    fn test_get_record_number() {
        let r = CSVRecord::new(vec![], HashMap::new(), None, 42, 100);
        assert_eq!(r.get_record_number(), 42);
        assert_eq!(r.get_character_position(), 100);
    }

    #[test]
    fn test_iteration() {
        let r = make_record(vec![Some("a"), None, Some("c")], &[]);
        let collected: Vec<Option<&str>> = r.into_iter().collect();
        assert_eq!(collected, vec![Some("a"), None, Some("c")]);
    }

    #[test]
    fn test_put_in() {
        let r = make_record(vec![Some("v1"), Some("v2")], &["c1", "c2"]);
        let mut m = HashMap::new();
        r.put_in(&mut m);
        assert_eq!(m.get("c1"), Some(&Some("v1".to_string())));
        assert_eq!(m.get("c2"), Some(&Some("v2".to_string())));
    }

    #[test]
    fn test_no_comment() {
        let r = make_record(vec![Some("a")], &["x"]);
        assert_eq!(r.get_comment(), None);
    }
}
