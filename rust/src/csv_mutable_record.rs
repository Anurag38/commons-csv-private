use std::collections::HashMap;
use crate::csv_record::CSVRecord;
use crate::error::CsvError;

/// A mutable version of CSVRecord using composition.
///
/// Mirrors Java's `CSVMutableRecord extends CSVRecord`: mutation methods operate
/// in-place on the inner record's fields instead of making a full copy each time.
#[derive(Debug, Clone)]
pub(crate) struct CSVMutableRecord {
    pub(crate) inner: CSVRecord,
}

impl CSVMutableRecord {
    pub(crate) fn new(
        values: Vec<Option<String>>,
        mapping: HashMap<String, usize>,
        comment: Option<String>,
        record_number: i64,
        character_position: i64,
    ) -> Self {
        CSVMutableRecord {
            inner: CSVRecord::new(values, mapping, comment, record_number, character_position),
        }
    }

    /// Sets the value at the given index in-place and returns `&mut self`.
    pub(crate) fn with_value_at_index(&mut self, index: usize, value: Option<String>) -> Result<&mut Self, CsvError> {
        if index >= self.inner.values.len() {
            return Err(CsvError::IllegalArgument(format!(
                "Index {} out of bounds for record of size {}",
                index, self.inner.values.len()
            )));
        }
        self.inner.values[index] = value;
        Ok(self)
    }

    /// Sets the value for the named column in-place and returns `&mut self`.
    pub(crate) fn with_value_by_name(&mut self, name: &str, value: Option<String>) -> Result<&mut Self, CsvError> {
        if self.inner.mapping.is_empty() {
            return Err(CsvError::IllegalState(
                "No header mapping was specified, the record values can't be accessed by name".into(),
            ));
        }
        let idx = *self.inner.mapping.get(name).ok_or_else(|| {
            CsvError::IllegalArgument(format!(
                "Mapping for {} not found, expected one of {:?}",
                name,
                self.inner.mapping.keys().collect::<Vec<_>>()
            ))
        })?;
        if idx >= self.inner.values.len() {
            return Err(CsvError::IllegalArgument(format!(
                "Column '{}' maps to index {} which is out of bounds for record of size {}",
                name, idx, self.inner.values.len()
            )));
        }
        self.inner.values[idx] = value;
        Ok(self)
    }

    /// Sets the comment in-place and returns `&mut self`. Matches Java `withComment`.
    pub(crate) fn with_comment(&mut self, comment: Option<String>) -> &mut Self {
        self.inner.comment = comment;
        self
    }

    /// Returns an immutable snapshot of the current state (a cloned CSVRecord).
    pub(crate) fn immutable(&self) -> CSVRecord {
        self.inner.clone()
    }

    /// Exposes a shared reference to the inner record.
    pub(crate) fn as_record(&self) -> &CSVRecord {
        &self.inner
    }
}

// ── Factory methods added to CSVRecord (same-crate inherent impl block) ──────

impl CSVRecord {
    /// Returns true if this record was produced by CSVMutableRecord.
    /// For plain CSVRecord this is always false.
    pub(crate) fn is_mutable(&self) -> bool {
        false
    }

    /// Return a copy of this record as a CSVMutableRecord (mirrors Java `mutable()`).
    pub(crate) fn mutable(&self) -> CSVMutableRecord {
        CSVMutableRecord::new(
            self.values.clone(),
            self.mapping.clone(),
            self.comment.clone(),
            self.record_number,
            self.character_position,
        )
    }

    /// Return a CSVRecord with the given indexed column value set (mirrors Java `withValue(int, String)`).
    ///
    /// If this record is already mutable-typed, prefer `CSVMutableRecord::with_value_at_index`
    /// for in-place mutation.
    pub(crate) fn with_value_at_index(&self, index: usize, value: Option<String>) -> Result<CSVRecord, CsvError> {
        if index >= self.values.len() {
            return Err(CsvError::IllegalArgument(format!(
                "Index {} out of bounds for record of size {}",
                index, self.values.len()
            )));
        }
        let mut r = self.clone();
        r.values[index] = value;
        Ok(r)
    }

    /// Return a CSVRecord with the given named column value set (mirrors Java `withValue(String, String)`).
    pub(crate) fn with_value_by_name(&self, name: &str, value: Option<String>) -> Result<CSVRecord, CsvError> {
        if self.mapping.is_empty() {
            return Err(CsvError::IllegalState(
                "No header mapping was specified, the record values can't be accessed by name".into(),
            ));
        }
        let idx = *self.mapping.get(name).ok_or_else(|| {
            CsvError::IllegalArgument(format!(
                "Mapping for {} not found, expected one of {:?}",
                name,
                self.mapping.keys().collect::<Vec<_>>()
            ))
        })?;
        if idx >= self.values.len() {
            return Err(CsvError::IllegalArgument(format!(
                "Column '{}' maps to index {} which is out of bounds for record of size {}",
                name, idx, self.values.len()
            )));
        }
        let mut r = self.clone();
        r.values[idx] = value;
        Ok(r)
    }

    /// Return a CSVRecord with the given comment set (mirrors Java `withComment(String)`).
    pub(crate) fn with_comment(&self, comment: Option<String>) -> CSVRecord {
        let mut r = self.clone();
        r.comment = comment;
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_record(values: Vec<Option<&str>>, headers: &[&str]) -> CSVRecord {
        let vals: Vec<Option<String>> = values.iter().map(|v| v.map(String::from)).collect();
        let mut mapping = HashMap::new();
        for (i, h) in headers.iter().enumerate() {
            mapping.insert(h.to_string(), i);
        }
        CSVRecord::new(vals, mapping, None, 1, 0)
    }

    // ── CSVMutableRecord tests ────────────────────────────────────────────────

    #[test]
    fn mutable_record_new() {
        let r = CSVMutableRecord::new(
            vec![Some("a".into()), Some("b".into())],
            HashMap::new(),
            None,
            1,
            0,
        );
        assert_eq!(r.inner.get(0), Some("a"));
        assert_eq!(r.inner.get(1), Some("b"));
    }

    #[test]
    fn with_comment_mutates_in_place() {
        let mut r = CSVMutableRecord::new(vec![], HashMap::new(), None, 1, 0);
        r.with_comment(Some("hello".into()));
        assert_eq!(r.inner.get_comment(), Some("hello"));
    }

    #[test]
    fn with_comment_clears_comment() {
        let mut r = CSVMutableRecord::new(vec![], HashMap::new(), Some("old".into()), 1, 0);
        r.with_comment(None);
        assert_eq!(r.inner.get_comment(), None);
    }

    #[test]
    fn with_comment_returns_mutable_record() {
        let mut r = CSVMutableRecord::new(vec![], HashMap::new(), None, 1, 0);
        // The method returns &mut Self so chaining works and it IS the mutable record
        let same = r.with_comment(Some("test".into()));
        assert_eq!(same.inner.get_comment(), Some("test"));
    }

    #[test]
    fn with_value_at_index_mutates_in_place() {
        let mut r = CSVMutableRecord::new(
            vec![Some("a".into()), Some("b".into())],
            HashMap::new(),
            None,
            1,
            0,
        );
        r.with_value_at_index(0, Some("x".into())).unwrap();
        assert_eq!(r.inner.get(0), Some("x"));
        assert_eq!(r.inner.get(1), Some("b"));
    }

    #[test]
    fn with_value_at_index_out_of_bounds() {
        let mut r = CSVMutableRecord::new(vec![Some("a".into())], HashMap::new(), None, 1, 0);
        assert!(r.with_value_at_index(5, Some("x".into())).is_err());
    }

    #[test]
    fn with_value_by_name_mutates_in_place() {
        let mut mapping = HashMap::new();
        mapping.insert("col".to_string(), 0usize);
        let mut r = CSVMutableRecord::new(vec![Some("old".into())], mapping, None, 1, 0);
        r.with_value_by_name("col", Some("new".into())).unwrap();
        assert_eq!(r.inner.get(0), Some("new"));
    }

    #[test]
    fn with_value_by_name_unknown_column() {
        let mut mapping = HashMap::new();
        mapping.insert("a".to_string(), 0usize);
        let mut r = CSVMutableRecord::new(vec![Some("v".into())], mapping, None, 1, 0);
        assert!(r.with_value_by_name("z", Some("x".into())).is_err());
    }

    #[test]
    fn with_value_by_name_no_mapping() {
        let mut r = CSVMutableRecord::new(vec![Some("v".into())], HashMap::new(), None, 1, 0);
        assert!(r.with_value_by_name("col", Some("x".into())).is_err());
    }

    #[test]
    fn immutable_returns_cloned_record() {
        let mut r = CSVMutableRecord::new(vec![Some("a".into())], HashMap::new(), None, 1, 0);
        r.with_value_at_index(0, Some("b".into())).unwrap();
        let frozen = r.immutable();
        // Frozen is a snapshot — further mutation doesn't affect it
        r.with_value_at_index(0, Some("c".into())).unwrap();
        assert_eq!(frozen.get(0), Some("b"));
        assert_eq!(r.inner.get(0), Some("c"));
    }

    // ── CSVRecord factory-method tests ────────────────────────────────────────

    #[test]
    fn record_mutable_makes_copy() {
        let rec = make_record(vec![Some("a"), Some("b")], &["x", "y"]);
        let mut m = rec.mutable();
        m.with_value_at_index(0, Some("z".into())).unwrap();
        // Original record is unchanged
        assert_eq!(rec.get(0), Some("a"));
        assert_eq!(m.inner.get(0), Some("z"));
    }

    #[test]
    fn record_is_mutable_false() {
        let rec = make_record(vec![Some("a")], &["x"]);
        assert!(!rec.is_mutable());
    }

    #[test]
    fn record_with_value_at_index() {
        let rec = make_record(vec![Some("a"), Some("b")], &["x", "y"]);
        let updated = rec.with_value_at_index(1, Some("Z".into())).unwrap();
        assert_eq!(updated.get(1), Some("Z"));
        assert_eq!(rec.get(1), Some("b")); // original unchanged
    }

    #[test]
    fn record_with_value_at_index_out_of_bounds() {
        let rec = make_record(vec![Some("a")], &["x"]);
        assert!(rec.with_value_at_index(10, Some("x".into())).is_err());
    }

    #[test]
    fn record_with_value_by_name() {
        let rec = make_record(vec![Some("a"), Some("b")], &["x", "y"]);
        let updated = rec.with_value_by_name("x", Some("A".into())).unwrap();
        assert_eq!(updated.get(0), Some("A"));
        assert_eq!(rec.get(0), Some("a")); // original unchanged
    }

    #[test]
    fn record_with_value_by_name_unknown() {
        let rec = make_record(vec![Some("a")], &["x"]);
        assert!(rec.with_value_by_name("z", Some("v".into())).is_err());
    }

    #[test]
    fn record_with_value_by_name_no_mapping() {
        let rec = CSVRecord::new(vec![Some("a".into())], HashMap::new(), None, 1, 0);
        assert!(rec.with_value_by_name("col", Some("v".into())).is_err());
    }

    #[test]
    fn record_with_comment() {
        let rec = make_record(vec![Some("a")], &["x"]);
        let updated = rec.with_comment(Some("new comment".into()));
        assert_eq!(updated.get_comment(), Some("new comment"));
        assert_eq!(rec.get_comment(), None); // original unchanged
    }

    #[test]
    fn record_with_comment_clears() {
        let rec = CSVRecord::new(vec![], HashMap::new(), Some("existing".into()), 1, 0);
        let updated = rec.with_comment(None);
        assert_eq!(updated.get_comment(), None);
        assert_eq!(rec.get_comment(), Some("existing"));
    }

    #[test]
    fn chaining_mutations_on_mutable_record() {
        let rec = make_record(vec![Some("a"), Some("b")], &["col1", "col2"]);
        let mut m = rec.mutable();
        m.with_value_by_name("col1", Some("X".into())).unwrap();
        m.with_value_by_name("col2", Some("Y".into())).unwrap();
        m.with_comment(Some("chained".into()));
        assert_eq!(m.inner.get(0), Some("X"));
        assert_eq!(m.inner.get(1), Some("Y"));
        assert_eq!(m.inner.get_comment(), Some("chained"));
    }

    #[test]
    fn mutable_record_as_record() {
        let r = CSVMutableRecord::new(vec![Some("v".into())], HashMap::new(), None, 5, 10);
        let rec = r.as_record();
        assert_eq!(rec.get_record_number(), 5);
        assert_eq!(rec.get_character_position(), 10);
    }
}
