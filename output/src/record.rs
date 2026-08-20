use std::collections::HashMap;
use std::sync::Arc;

use crate::error::CsvError;

/// A CSV record parsed from a CSV file.
///
/// Mirrors CSVRecord.java from Apache Commons CSV.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    /// The values of the record. None represents a null value (from null_string).
    values: Vec<Option<String>>,
    /// Optional header name -> index mapping (shared from parser).
    header_map: Option<Arc<HashMap<String, usize>>>,
    /// The accumulated comment for this record, if any.
    comment: Option<String>,
    /// The record number (1-based).
    record_number: i64,
    /// The character position in the source stream (byte position is out of scope -> 0).
    character_position: i64,
}

impl CsvRecord {
    /// Constructs a new CsvRecord.
    pub fn new(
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

    /// Returns a value by index (0-based).
    ///
    /// Returns `Ok(None)` if the value is null (matched null_string).
    /// Returns `Err(IndexOutOfBounds)` if the index is out of range.
    pub fn get(&self, index: usize) -> Result<Option<&str>, CsvError> {
        self.values
            .get(index)
            .map(|v| v.as_deref())
            .ok_or_else(|| {
                CsvError::IndexOutOfBounds(format!(
                    "Index {} is out of bounds for record with {} values",
                    index,
                    self.values.len()
                ))
            })
    }

    /// Returns a value by column name.
    ///
    /// Errors:
    /// - `IllegalState` if no header mapping is present.
    /// - `IllegalArgument` if the name is not in the header map.
    /// - `IllegalArgument` if the record does not have a value at the mapped index (inconsistent).
    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvError> {
        let header_map = self.header_map.as_ref().ok_or_else(|| {
            CsvError::IllegalState(
                "No header mapping was specified, the record values can't be accessed by name"
                    .to_string(),
            )
        })?;

        let index = header_map.get(name).ok_or_else(|| {
            let keys: Vec<&String> = header_map.keys().collect();
            CsvError::IllegalArgument(format!(
                "Mapping for {} not found, expected one of {:?}",
                name, keys
            ))
        })?;

        self.values.get(*index).map(|v| v.as_deref()).ok_or_else(|| {
            CsvError::IllegalArgument(format!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                index,
                self.values.len()
            ))
        })
    }

    /// Returns the comment for this record, if any.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns true if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Returns the record number.
    pub fn record_number(&self) -> i64 {
        self.record_number
    }

    /// Returns the character position of this record in the source stream.
    pub fn character_position(&self) -> i64 {
        self.character_position
    }

    /// Returns true if the record size matches the header size (or no header is present).
    pub fn is_consistent(&self) -> bool {
        match &self.header_map {
            None => true,
            Some(map) => map.len() == self.values.len(),
        }
    }

    /// Returns true if the given column name is mapped in the header.
    pub fn is_mapped(&self, name: &str) -> bool {
        match &self.header_map {
            None => false,
            Some(map) => map.contains_key(name),
        }
    }

    /// Returns true if the given column index has a value (i.e., the index is valid).
    pub fn is_set_by_index(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Returns true if the given column name is mapped and within the record's value range.
    pub fn is_set(&self, name: &str) -> bool {
        match &self.header_map {
            None => false,
            Some(map) => {
                if let Some(&index) = map.get(name) {
                    index < self.values.len()
                } else {
                    false
                }
            }
        }
    }

    /// Returns the number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns a copy of the values as a Vec of optional strings.
    pub fn to_list(&self) -> Vec<Option<String>> {
        self.values.clone()
    }

    /// Returns the values as a reference slice.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }

    /// Returns a map of header name to value (only for mapped headers within range).
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let mut map = HashMap::new();
        if let Some(header_map) = &self.header_map {
            for (key, &index) in header_map.iter() {
                if index < self.values.len() {
                    map.insert(key.clone(), self.values[index].clone());
                }
            }
        }
        map
    }

    /// Inserts all mapped header->value pairs into the provided map.
    pub fn put_in<'a>(&self, map: &'a mut HashMap<String, Option<String>>) -> &'a mut HashMap<String, Option<String>> {
        if let Some(header_map) = &self.header_map {
            for (key, &index) in header_map.iter() {
                if index < self.values.len() {
                    map.insert(key.clone(), self.values[index].clone());
                }
            }
        }
        map
    }

    /// Returns the header map (if any).
    pub fn header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_deref()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn make_record(values: Vec<Option<String>>, headers: Option<Vec<(&str, usize)>>) -> CsvRecord {
        let header_map = headers.map(|h| {
            Arc::new(h.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<HashMap<_, _>>())
        });
        CsvRecord::new(values, header_map, None, 1, 0)
    }

    #[test]
    fn test_get_by_index() {
        let r = make_record(vec![Some("a".into()), Some("b".into()), None], None);
        assert_eq!(r.get(0).unwrap(), Some("a"));
        assert_eq!(r.get(1).unwrap(), Some("b"));
        assert_eq!(r.get(2).unwrap(), None);
        assert!(matches!(r.get(5), Err(CsvError::IndexOutOfBounds(_))));
    }

    #[test]
    fn test_get_by_name_no_header() {
        let r = make_record(vec![Some("a".into())], None);
        assert!(matches!(r.get_by_name("x"), Err(CsvError::IllegalState(_))));
    }

    #[test]
    fn test_get_by_name_unmapped() {
        let r = make_record(vec![Some("a".into())], Some(vec![("col1", 0)]));
        assert!(matches!(r.get_by_name("missing"), Err(CsvError::IllegalArgument(_))));
    }

    #[test]
    fn test_get_by_name_inconsistent() {
        let r = make_record(vec![Some("a".into())], Some(vec![("col1", 0), ("col2", 1)]));
        // col2 maps to index 1 but we only have 1 value
        assert!(matches!(r.get_by_name("col2"), Err(CsvError::IllegalArgument(_))));
    }

    #[test]
    fn test_get_by_name_ok() {
        let r = make_record(vec![Some("hello".into()), None], Some(vec![("a", 0), ("b", 1)]));
        assert_eq!(r.get_by_name("a").unwrap(), Some("hello"));
        assert_eq!(r.get_by_name("b").unwrap(), None);
    }

    #[test]
    fn test_is_consistent() {
        let r = make_record(vec![Some("a".into())], Some(vec![("col1", 0)]));
        assert!(r.is_consistent());
        let r2 = make_record(vec![Some("a".into())], Some(vec![("col1", 0), ("col2", 1)]));
        assert!(!r2.is_consistent());
    }

    #[test]
    fn test_is_mapped_is_set() {
        let r = make_record(vec![Some("a".into())], Some(vec![("col1", 0)]));
        assert!(r.is_mapped("col1"));
        assert!(!r.is_mapped("col2"));
        assert!(r.is_set("col1"));
        assert!(!r.is_set("col2"));
        assert!(r.is_set_by_index(0));
        assert!(!r.is_set_by_index(1));
    }

    #[test]
    fn test_to_map() {
        let r = make_record(vec![Some("v1".into()), Some("v2".into())], Some(vec![("a", 0), ("b", 1)]));
        let m = r.to_map();
        assert_eq!(m.get("a").unwrap().as_deref(), Some("v1"));
        assert_eq!(m.get("b").unwrap().as_deref(), Some("v2"));
    }

    #[test]
    fn test_comment() {
        let r = CsvRecord::new(vec![], None, Some("my comment".into()), 3, 0);
        assert!(r.has_comment());
        assert_eq!(r.comment(), Some("my comment"));
        assert_eq!(r.record_number(), 3);
    }
}
