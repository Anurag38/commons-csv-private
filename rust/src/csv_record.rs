use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

/// Error type returned by name-based lookups on [`CsvRecord`].
#[derive(Debug, PartialEq)]
pub enum CsvRecordError {
    /// No header mapping was provided when the record was constructed.
    NoHeaderMapping,
    /// The requested column name is not present in the header map.
    UnmappedName(String),
    /// The header map contains an entry for the name but the record has fewer values.
    IndexOutOfBounds { name: String, index: usize, record_len: usize },
}

impl fmt::Display for CsvRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvRecordError::NoHeaderMapping => write!(
                f,
                "No header mapping was specified, the record values can't be accessed by name"
            ),
            CsvRecordError::UnmappedName(name) => {
                write!(f, "Mapping for {} not found", name)
            }
            CsvRecordError::IndexOutOfBounds { name, index, record_len } => write!(
                f,
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name, index, record_len
            ),
        }
    }
}

impl std::error::Error for CsvRecordError {}

/// A parsed CSV record. Values are owned (`Vec<String>`) so records are `'static`.
///
/// The optional header map is shared via `Rc` so multiple records from the same
/// parser can reference the same map without copying.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    values: Vec<String>,
    header_map: Option<Rc<HashMap<String, usize>>>,
    comment: Option<String>,
    record_number: u64,
    character_position: u64,
    byte_position: u64,
}

impl CsvRecord {
    /// Constructs a new `CsvRecord`.
    ///
    /// `values` — the field values for this record.
    /// `header_map` — optional shared map of column-name → 0-based index.
    /// `comment` — optional comment text attached to this record.
    /// `record_number` — 1-based record number within the source.
    /// `character_position` — start position in characters from the source stream.
    /// `byte_position` — start position in bytes from the source stream.
    pub fn new(
        values: Vec<String>,
        header_map: Option<Rc<HashMap<String, usize>>>,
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

    /// Returns the value at `index` (0-based), or `None` if out of range.
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values.get(index).map(String::as_str)
    }

    /// Returns the value for column `name`.
    ///
    /// # Errors
    /// - [`CsvRecordError::NoHeaderMapping`] if no header map was provided.
    /// - [`CsvRecordError::UnmappedName`] if `name` is not in the header map.
    /// - [`CsvRecordError::IndexOutOfBounds`] if the mapped index exceeds the record length.
    pub fn get_by_name(&self, name: &str) -> Result<&str, CsvRecordError> {
        let map = self
            .header_map
            .as_ref()
            .ok_or(CsvRecordError::NoHeaderMapping)?;
        let &index = map
            .get(name)
            .ok_or_else(|| CsvRecordError::UnmappedName(name.to_string()))?;
        self.values.get(index).map(String::as_str).ok_or_else(|| {
            CsvRecordError::IndexOutOfBounds {
                name: name.to_string(),
                index,
                record_len: self.values.len(),
            }
        })
    }

    /// Returns the starting byte position of this record in the source stream.
    pub fn get_byte_position(&self) -> u64 {
        self.byte_position
    }

    /// Returns the starting character position of this record in the source stream.
    pub fn get_character_position(&self) -> u64 {
        self.character_position
    }

    /// Returns the comment attached to this record, if any.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns the shared header map, if any.
    pub fn get_header_map(&self) -> Option<&Rc<HashMap<String, usize>>> {
        self.header_map.as_ref()
    }

    /// Returns the 1-based record number within the source.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns `true` if this record has an attached comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Returns `true` if the number of values equals the number of mapped headers
    /// (or there is no header map).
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

    /// Returns `true` if `index` is within the bounds of this record's values.
    pub fn is_set(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Returns `true` if `name` is mapped and its index is within bounds.
    pub fn is_set_by_name(&self, name: &str) -> bool {
        match &self.header_map {
            None => false,
            Some(map) => map.get(name).map_or(false, |&i| i < self.values.len()),
        }
    }

    /// Returns the number of values in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns an iterator over the values of this record.
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.values.iter()
    }

    /// Returns a new `Vec` containing clones of the record's values.
    pub fn to_list(&self) -> Vec<String> {
        self.values.clone()
    }

    /// Builds a `HashMap<String, String>` from header name → value.
    ///
    /// Returns an empty map if no header mapping is present.
    /// When duplicate header names exist, the last-defined mapping wins (matches Java behaviour).
    pub fn to_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        self.put_in(&mut map);
        map
    }

    /// Inserts all header→value pairs for this record into `map`.
    ///
    /// Only columns whose index is within bounds are inserted.
    /// Returns a reference to `map` for convenience.
    pub fn put_in<'a>(&self, map: &'a mut HashMap<String, String>) -> &'a mut HashMap<String, String> {
        if let Some(header_map) = &self.header_map {
            for (key, &index) in header_map.iter() {
                if index < self.values.len() {
                    map.insert(key.clone(), self.values[index].clone());
                }
            }
        }
        map
    }

    /// Returns a reference to the raw values slice.
    pub fn values(&self) -> &[String] {
        &self.values
    }
}

impl fmt::Display for CsvRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CSVRecord [comment='{}', recordNumber={}, values={:?}]",
            self.comment.as_deref().unwrap_or(""),
            self.record_number,
            self.values
        )
    }
}

impl IntoIterator for CsvRecord {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.into_iter()
    }
}

impl<'a> IntoIterator for &'a CsvRecord {
    type Item = &'a String;
    type IntoIter = std::slice::Iter<'a, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    fn make_header(pairs: &[(&str, usize)]) -> Rc<HashMap<String, usize>> {
        Rc::new(pairs.iter().map(|&(k, v)| (k.to_string(), v)).collect())
    }

    fn simple_record() -> CsvRecord {
        CsvRecord::new(
            vec!["a".into(), "b".into(), "c".into()],
            None,
            None,
            1,
            0,
            0,
        )
    }

    fn mapped_record() -> CsvRecord {
        let header = make_header(&[("first", 0), ("second", 1), ("third", 2)]);
        CsvRecord::new(
            vec!["x".into(), "y".into(), "z".into()],
            Some(header),
            None,
            1,
            0,
            0,
        )
    }

    // ── get by index ────────────────────────────────────────────────────────

    #[test]
    fn get_by_index_valid() {
        let r = simple_record();
        assert_eq!(r.get(0), Some("a"));
        assert_eq!(r.get(1), Some("b"));
        assert_eq!(r.get(2), Some("c"));
    }

    #[test]
    fn get_by_index_out_of_bounds_returns_none() {
        let r = simple_record();
        assert_eq!(r.get(3), None);
        assert_eq!(r.get(100), None);
    }

    // ── get by name ─────────────────────────────────────────────────────────

    #[test]
    fn get_by_name_valid() {
        let r = mapped_record();
        assert_eq!(r.get_by_name("first"), Ok("x"));
        assert_eq!(r.get_by_name("second"), Ok("y"));
        assert_eq!(r.get_by_name("third"), Ok("z"));
    }

    #[test]
    fn get_by_name_no_header_returns_error() {
        let r = simple_record();
        assert_eq!(r.get_by_name("foo"), Err(CsvRecordError::NoHeaderMapping));
    }

    #[test]
    fn get_by_name_unmapped_returns_error() {
        let r = mapped_record();
        assert!(matches!(
            r.get_by_name("missing"),
            Err(CsvRecordError::UnmappedName(_))
        ));
    }

    #[test]
    fn get_by_name_index_out_of_bounds_returns_error() {
        let header = make_header(&[("col", 5)]);
        let r = CsvRecord::new(vec!["v".into()], Some(header), None, 1, 0, 0);
        assert!(matches!(
            r.get_by_name("col"),
            Err(CsvRecordError::IndexOutOfBounds { .. })
        ));
    }

    // ── positional metadata ──────────────────────────────────────────────────

    #[test]
    fn positions_round_trip() {
        let r = CsvRecord::new(vec![], None, None, 42, 100, 200);
        assert_eq!(r.get_record_number(), 42);
        assert_eq!(r.get_character_position(), 100);
        assert_eq!(r.get_byte_position(), 200);
    }

    // ── comment ──────────────────────────────────────────────────────────────

    #[test]
    fn has_comment_when_set() {
        let r = CsvRecord::new(vec![], None, Some("a comment".into()), 1, 0, 0);
        assert!(r.has_comment());
        assert_eq!(r.get_comment(), Some("a comment"));
    }

    #[test]
    fn has_no_comment_when_absent() {
        let r = simple_record();
        assert!(!r.has_comment());
        assert_eq!(r.get_comment(), None);
    }

    // ── is_consistent ────────────────────────────────────────────────────────

    #[test]
    fn is_consistent_no_header() {
        let r = simple_record();
        assert!(r.is_consistent());
    }

    #[test]
    fn is_consistent_matching_sizes() {
        let r = mapped_record(); // 3 headers, 3 values
        assert!(r.is_consistent());
    }

    #[test]
    fn is_consistent_mismatched_sizes() {
        let header = make_header(&[("a", 0), ("b", 1), ("c", 2), ("d", 3)]);
        let r = CsvRecord::new(vec!["v1".into(), "v2".into()], Some(header), None, 1, 0, 0);
        assert!(!r.is_consistent());
    }

    // ── is_mapped ────────────────────────────────────────────────────────────

    #[test]
    fn is_mapped_true_for_known_column() {
        let r = mapped_record();
        assert!(r.is_mapped("first"));
    }

    #[test]
    fn is_mapped_false_for_unknown_column() {
        let r = mapped_record();
        assert!(!r.is_mapped("nope"));
    }

    #[test]
    fn is_mapped_false_without_header() {
        let r = simple_record();
        assert!(!r.is_mapped("a"));
    }

    // ── is_set ───────────────────────────────────────────────────────────────

    #[test]
    fn is_set_by_index() {
        let r = simple_record();
        assert!(r.is_set(0));
        assert!(r.is_set(2));
        assert!(!r.is_set(3));
    }

    #[test]
    fn is_set_by_name_true() {
        let r = mapped_record();
        assert!(r.is_set_by_name("first"));
    }

    #[test]
    fn is_set_by_name_false_unmapped() {
        let r = mapped_record();
        assert!(!r.is_set_by_name("ghost"));
    }

    #[test]
    fn is_set_by_name_false_index_out_of_bounds() {
        let header = make_header(&[("col", 10)]);
        let r = CsvRecord::new(vec!["v".into()], Some(header), None, 1, 0, 0);
        assert!(!r.is_set_by_name("col"));
    }

    // ── size ─────────────────────────────────────────────────────────────────

    #[test]
    fn size_reflects_number_of_values() {
        assert_eq!(simple_record().size(), 3);
        assert_eq!(CsvRecord::new(vec![], None, None, 1, 0, 0).size(), 0);
    }

    // ── to_list ──────────────────────────────────────────────────────────────

    #[test]
    fn to_list_clones_values() {
        let r = simple_record();
        let list = r.to_list();
        assert_eq!(list, vec!["a", "b", "c"]);
    }

    // ── to_map ───────────────────────────────────────────────────────────────

    #[test]
    fn to_map_with_header() {
        let r = mapped_record();
        let m = r.to_map();
        assert_eq!(m.get("first").map(String::as_str), Some("x"));
        assert_eq!(m.get("second").map(String::as_str), Some("y"));
        assert_eq!(m.get("third").map(String::as_str), Some("z"));
    }

    #[test]
    fn to_map_without_header_is_empty() {
        let r = simple_record();
        assert!(r.to_map().is_empty());
    }

    #[test]
    fn to_map_skips_out_of_bounds_indices() {
        let header = make_header(&[("in", 0), ("out", 5)]);
        let r = CsvRecord::new(vec!["here".into()], Some(header), None, 1, 0, 0);
        let m = r.to_map();
        assert_eq!(m.get("in").map(String::as_str), Some("here"));
        assert!(!m.contains_key("out"));
    }

    // ── put_in ───────────────────────────────────────────────────────────────

    #[test]
    fn put_in_populates_map() {
        let r = mapped_record();
        let mut m = HashMap::new();
        r.put_in(&mut m);
        assert_eq!(m.len(), 3);
        assert_eq!(m["first"], "x");
    }

    // ── values ───────────────────────────────────────────────────────────────

    #[test]
    fn values_returns_slice() {
        let r = simple_record();
        assert_eq!(r.values(), &["a", "b", "c"]);
    }

    // ── iterator ─────────────────────────────────────────────────────────────

    #[test]
    fn iter_visits_all_values() {
        let r = simple_record();
        let collected: Vec<&str> = r.iter().map(String::as_str).collect();
        assert_eq!(collected, vec!["a", "b", "c"]);
    }

    #[test]
    fn into_iter_consumes_record() {
        let r = simple_record();
        let collected: Vec<String> = r.into_iter().collect();
        assert_eq!(collected, vec!["a", "b", "c"]);
    }

    #[test]
    fn ref_into_iter() {
        let r = simple_record();
        let collected: Vec<&String> = (&r).into_iter().collect();
        assert_eq!(collected.len(), 3);
    }

    // ── Display ──────────────────────────────────────────────────────────────

    #[test]
    fn display_format() {
        let r = CsvRecord::new(
            vec!["a".into(), "b".into()],
            None,
            Some("cmt".into()),
            7,
            0,
            0,
        );
        let s = format!("{}", r);
        assert!(s.contains("cmt"));
        assert!(s.contains('7'));
        assert!(s.contains('"'));
    }

    // ── header map sharing via Rc ─────────────────────────────────────────────

    #[test]
    fn shared_header_map_via_rc() {
        let header = make_header(&[("col", 0)]);
        let r1 = CsvRecord::new(vec!["v1".into()], Some(Rc::clone(&header)), None, 1, 0, 0);
        let r2 = CsvRecord::new(vec!["v2".into()], Some(Rc::clone(&header)), None, 2, 0, 0);
        assert_eq!(r1.get_by_name("col"), Ok("v1"));
        assert_eq!(r2.get_by_name("col"), Ok("v2"));
        // The map is actually the same allocation
        assert!(Rc::ptr_eq(
            r1.get_header_map().unwrap(),
            r2.get_header_map().unwrap()
        ));
    }

    // ── empty values default ─────────────────────────────────────────────────

    #[test]
    fn empty_record_is_consistent() {
        let r = CsvRecord::new(vec![], None, None, 1, 0, 0);
        assert!(r.is_consistent());
        assert_eq!(r.size(), 0);
        assert!(r.to_list().is_empty());
        assert!(r.to_map().is_empty());
    }
}
