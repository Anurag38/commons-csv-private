use std::collections::HashMap;

/// A CSV record parsed from a CSV file.
pub struct CsvRecord {
    values: Vec<String>,
    header_map: Option<HashMap<String, usize>>,
    comment: Option<String>,
    record_number: u64,
    character_position: u64,
    byte_position: u64,
}

impl CsvRecord {
    pub fn new(
        values: Vec<String>,
        header_map: Option<HashMap<String, usize>>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
        byte_position: u64,
    ) -> Self {
        Self {
            values,
            header_map,
            comment,
            record_number,
            character_position,
            byte_position,
        }
    }

    /// Returns a value by index (0-based). Panics if out of bounds.
    pub fn get(&self, index: usize) -> &str {
        &self.values[index]
    }

    /// Returns a value by column name.
    ///
    /// Returns `Err` if no header mapping was provided, if the name is not mapped,
    /// or if the record is inconsistent (index out of bounds).
    pub fn get_by_name(&self, name: &str) -> Result<&str, String> {
        let header_map = self.header_map.as_ref().ok_or_else(|| {
            "No header mapping was specified, the record values can't be accessed by name"
                .to_string()
        })?;
        let index = header_map.get(name).ok_or_else(|| {
            format!(
                "Mapping for {} not found, expected one of {:?}",
                name,
                header_map.keys().collect::<Vec<_>>()
            )
        })?;
        self.values.get(*index).map(|s| s.as_str()).ok_or_else(|| {
            format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                index,
                self.values.len()
            )
        })
    }

    /// Returns the starting byte position of this record in the source stream.
    pub fn byte_position(&self) -> u64 {
        self.byte_position
    }

    /// Returns the starting character position of this record in the source stream.
    pub fn character_position(&self) -> u64 {
        self.character_position
    }

    /// Returns the comment for this record, if any.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns the record number.
    pub fn record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns true if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Returns true if the record size matches the header size (or no header).
    pub fn is_consistent(&self) -> bool {
        match &self.header_map {
            None => true,
            Some(map) => map.len() == self.values.len(),
        }
    }

    /// Returns true if the given column name is mapped in the header.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.header_map
            .as_ref()
            .map(|m| m.contains_key(name))
            .unwrap_or(false)
    }

    /// Returns true if the given index is within the record bounds.
    pub fn is_set_by_index(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Returns true if the given column name is mapped and has a value in this record.
    pub fn is_set(&self, name: &str) -> bool {
        self.is_mapped(name)
            && self
                .header_map
                .as_ref()
                .and_then(|m| m.get(name))
                .map(|&idx| idx < self.values.len())
                .unwrap_or(false)
    }

    /// Returns the number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns all values as a slice.
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Converts this record to a `Vec<String>`.
    pub fn to_list(&self) -> Vec<String> {
        self.values.clone()
    }

    /// Converts this record to a `HashMap<String, String>` using the header map.
    /// Returns an empty map if no header mapping is available.
    pub fn to_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        if let Some(header_map) = &self.header_map {
            for (key, &idx) in header_map {
                if idx < self.values.len() {
                    map.insert(key.clone(), self.values[idx].clone());
                }
            }
        }
        map
    }

    /// Returns the header map if available.
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_ref()
    }
}

impl std::fmt::Display for CsvRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "CSVRecord [comment='{:?}', recordNumber={}, values={:?}]",
            self.comment, self.record_number, self.values
        )
    }
}

impl<'a> IntoIterator for &'a CsvRecord {
    type Item = &'a String;
    type IntoIter = std::slice::Iter<'a, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.iter()
    }
}

impl IntoIterator for CsvRecord {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_record_no_header(values: Vec<&str>) -> CsvRecord {
        CsvRecord::new(
            values.iter().map(|s| s.to_string()).collect(),
            None,
            None,
            1,
            0,
            0,
        )
    }

    fn make_header_map(headers: &[&str]) -> HashMap<String, usize> {
        headers
            .iter()
            .enumerate()
            .map(|(i, &h)| (h.to_string(), i))
            .collect()
    }

    fn make_record_with_header(values: Vec<&str>, headers: &[&str]) -> CsvRecord {
        CsvRecord::new(
            values.iter().map(|s| s.to_string()).collect(),
            Some(make_header_map(headers)),
            None,
            1,
            0,
            0,
        )
    }

    #[test]
    fn test_get_by_index() {
        let record = make_record_no_header(vec!["a", "b", "c"]);
        assert_eq!(record.get(0), "a");
        assert_eq!(record.get(1), "b");
        assert_eq!(record.get(2), "c");
    }

    #[test]
    #[should_panic]
    fn test_get_by_index_out_of_bounds() {
        let record = make_record_no_header(vec!["a"]);
        record.get(5);
    }

    #[test]
    fn test_get_by_name() {
        let record = make_record_with_header(vec!["val1", "val2"], &["col1", "col2"]);
        assert_eq!(record.get_by_name("col1").unwrap(), "val1");
        assert_eq!(record.get_by_name("col2").unwrap(), "val2");
    }

    #[test]
    fn test_get_by_name_no_header() {
        let record = make_record_no_header(vec!["a"]);
        let err = record.get_by_name("x").unwrap_err();
        assert!(err.contains("No header mapping"));
    }

    #[test]
    fn test_get_by_name_unknown_column() {
        let record = make_record_with_header(vec!["val1"], &["col1"]);
        let err = record.get_by_name("nonexistent").unwrap_err();
        assert!(err.contains("Mapping for nonexistent not found"));
    }

    #[test]
    fn test_get_by_name_inconsistent() {
        // header says index 1 exists but record has only 1 value
        let mut header_map = HashMap::new();
        header_map.insert("col1".to_string(), 0usize);
        header_map.insert("col2".to_string(), 1usize);
        let record = CsvRecord::new(
            vec!["only_one".to_string()],
            Some(header_map),
            None,
            1,
            0,
            0,
        );
        let err = record.get_by_name("col2").unwrap_err();
        assert!(err.contains("Index for header 'col2'"));
    }

    #[test]
    fn test_size() {
        let record = make_record_no_header(vec!["a", "b", "c"]);
        assert_eq!(record.size(), 3);
    }

    #[test]
    fn test_size_empty() {
        let record = make_record_no_header(vec![]);
        assert_eq!(record.size(), 0);
    }

    #[test]
    fn test_is_consistent_no_header() {
        let record = make_record_no_header(vec!["a", "b"]);
        assert!(record.is_consistent());
    }

    #[test]
    fn test_is_consistent_matching_header() {
        let record = make_record_with_header(vec!["a", "b"], &["col1", "col2"]);
        assert!(record.is_consistent());
    }

    #[test]
    fn test_is_consistent_mismatched_header() {
        let record = make_record_with_header(vec!["a"], &["col1", "col2"]);
        assert!(!record.is_consistent());
    }

    #[test]
    fn test_is_mapped() {
        let record = make_record_with_header(vec!["a", "b"], &["col1", "col2"]);
        assert!(record.is_mapped("col1"));
        assert!(!record.is_mapped("col3"));
    }

    #[test]
    fn test_is_mapped_no_header() {
        let record = make_record_no_header(vec!["a"]);
        assert!(!record.is_mapped("col1"));
    }

    #[test]
    fn test_is_set_by_index() {
        let record = make_record_no_header(vec!["a", "b"]);
        assert!(record.is_set_by_index(0));
        assert!(record.is_set_by_index(1));
        assert!(!record.is_set_by_index(2));
    }

    #[test]
    fn test_is_set_by_name() {
        let record = make_record_with_header(vec!["a", "b"], &["col1", "col2"]);
        assert!(record.is_set("col1"));
        assert!(record.is_set("col2"));
        assert!(!record.is_set("col3"));
    }

    #[test]
    fn test_is_set_by_name_inconsistent() {
        // col2 maps to index 1 but only 1 value
        let mut header_map = HashMap::new();
        header_map.insert("col1".to_string(), 0usize);
        header_map.insert("col2".to_string(), 1usize);
        let record = CsvRecord::new(
            vec!["only_one".to_string()],
            Some(header_map),
            None,
            1,
            0,
            0,
        );
        assert!(record.is_set("col1"));
        assert!(!record.is_set("col2"));
    }

    #[test]
    fn test_to_map() {
        let record = make_record_with_header(vec!["val1", "val2"], &["col1", "col2"]);
        let map = record.to_map();
        assert_eq!(map.get("col1").unwrap(), "val1");
        assert_eq!(map.get("col2").unwrap(), "val2");
    }

    #[test]
    fn test_to_map_no_header() {
        let record = make_record_no_header(vec!["a", "b"]);
        let map = record.to_map();
        assert!(map.is_empty());
    }

    #[test]
    fn test_to_map_inconsistent() {
        // col2 maps to index 1 but only 1 value — should only include col1
        let mut header_map = HashMap::new();
        header_map.insert("col1".to_string(), 0usize);
        header_map.insert("col2".to_string(), 1usize);
        let record = CsvRecord::new(
            vec!["only_one".to_string()],
            Some(header_map),
            None,
            1,
            0,
            0,
        );
        let map = record.to_map();
        assert_eq!(map.len(), 1);
        assert_eq!(map.get("col1").unwrap(), "only_one");
        assert!(!map.contains_key("col2"));
    }

    #[test]
    fn test_to_list() {
        let record = make_record_no_header(vec!["a", "b", "c"]);
        assert_eq!(record.to_list(), vec!["a", "b", "c"]);
    }

    #[test]
    fn test_comment() {
        let record = CsvRecord::new(
            vec!["a".to_string()],
            None,
            Some("my comment".to_string()),
            1,
            0,
            0,
        );
        assert!(record.has_comment());
        assert_eq!(record.comment().unwrap(), "my comment");
    }

    #[test]
    fn test_no_comment() {
        let record = make_record_no_header(vec!["a"]);
        assert!(!record.has_comment());
        assert!(record.comment().is_none());
    }

    #[test]
    fn test_record_number() {
        let record = CsvRecord::new(vec![], None, None, 42, 0, 0);
        assert_eq!(record.record_number(), 42);
    }

    #[test]
    fn test_positions() {
        let record = CsvRecord::new(vec![], None, None, 1, 100, 200);
        assert_eq!(record.character_position(), 100);
        assert_eq!(record.byte_position(), 200);
    }

    #[test]
    fn test_iterator_by_ref() {
        let record = make_record_no_header(vec!["x", "y", "z"]);
        let collected: Vec<&String> = (&record).into_iter().collect();
        assert_eq!(collected.len(), 3);
        assert_eq!(collected[0], "x");
        assert_eq!(collected[2], "z");
    }

    #[test]
    fn test_iterator_owned() {
        let record = make_record_no_header(vec!["x", "y", "z"]);
        let collected: Vec<String> = record.into_iter().collect();
        assert_eq!(collected, vec!["x", "y", "z"]);
    }

    #[test]
    fn test_values_slice() {
        let record = make_record_no_header(vec!["a", "b"]);
        assert_eq!(record.values(), &["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn test_display() {
        let record = CsvRecord::new(
            vec!["a".to_string()],
            None,
            Some("c".to_string()),
            5,
            0,
            0,
        );
        let s = format!("{}", record);
        assert!(s.contains("CSVRecord"));
        assert!(s.contains("recordNumber=5"));
    }
}
