use std::collections::HashMap;
use std::rc::Rc;

use crate::csv_exception::CsvError;

/// A parsed CSV record, analogous to `CSVRecord.java` in Apache Commons CSV.
///
/// Holds the raw field values for one record along with optional metadata:
/// the comment line preceding the record, its 1-based record number within the
/// stream, and the character/byte offsets at which the record started.
///
/// A shared header map (from the owning format/parser) allows field lookup by
/// name.  The back-reference is held via `Rc` to avoid a hard parser cycle.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    /// Raw field values in column order.
    values: Vec<String>,
    /// Optional comment immediately preceding this record.
    comment: Option<String>,
    /// 1-based record counter within the stream (0 if unknown).
    record_number: u64,
    /// Offset of the record start in characters from the beginning of input.
    character_position: u64,
    /// Offset of the record start in bytes from the beginning of input.
    byte_position: u64,
    /// Shared header map: column name → index. `None` if no header was defined.
    header_map: Option<Rc<HashMap<String, usize>>>,
}

impl CsvRecord {
    /// Constructs a new `CsvRecord`.
    ///
    /// * `values` – the parsed fields (in column order)
    /// * `comment` – the comment line preceding this record, if any
    /// * `record_number` – 1-based position in the stream (0 = unknown)
    /// * `character_position` – character offset of the record start
    /// * `byte_position` – byte offset of the record start
    /// * `header_map` – shared mapping from column name to zero-based index
    pub fn new(
        values: Vec<String>,
        comment: Option<String>,
        record_number: u64,
        character_position: u64,
        byte_position: u64,
        header_map: Option<Rc<HashMap<String, usize>>>,
    ) -> Self {
        CsvRecord {
            values,
            comment,
            record_number,
            character_position,
            byte_position,
            header_map,
        }
    }

    // ── Field access by index ─────────────────────────────────────────────────

    /// Returns the value at `index`, or an error if out of bounds.
    ///
    /// Mirrors `CSVRecord.get(int)`.
    pub fn get(&self, index: usize) -> Result<&str, CsvError> {
        self.values.get(index).map(|s| s.as_str()).ok_or_else(|| {
            CsvError::new(format!(
                "Index for header {} is {} but CSVRecord only has {} values!",
                index,
                index,
                self.values.len()
            ))
        })
    }

    // ── Field access by name ──────────────────────────────────────────────────

    /// Returns the value for the column with the given `name`, or an error if
    /// the name is not in the header or the corresponding index is out of range.
    ///
    /// Mirrors `CSVRecord.get(String)`.
    pub fn get_name(&self, name: &str) -> Result<&str, CsvError> {
        let map = self.header_map.as_ref().ok_or_else(|| {
            CsvError::new("No header mapping was specified, the record values can't be accessed by name.")
        })?;
        let index = map.get(name).copied().ok_or_else(|| {
            CsvError::new(format!("Mapping for {} not found, expected one of {:?}", name, map.keys().collect::<Vec<_>>()))
        })?;
        self.get(index)
    }

    /// Returns the value for the column whose name matches `enum_name.to_string()`.
    ///
    /// Mirrors the Java `get(Enum<?>)` overload, which calls `toString()` on the
    /// enum value and then delegates to `get(String)`.
    pub fn get_enum(&self, enum_name: &dyn std::fmt::Display) -> Result<&str, CsvError> {
        self.get_name(&enum_name.to_string())
    }

    // ── Presence checks ───────────────────────────────────────────────────────

    /// Returns `true` if a field exists at `index` (i.e. `index < size()`).
    ///
    /// Mirrors `CSVRecord.isSet(int)`.
    pub fn is_set_index(&self, index: usize) -> bool {
        index < self.values.len()
    }

    /// Returns `true` if the header map contains `name` and the corresponding
    /// index is within the values array.
    ///
    /// Mirrors `CSVRecord.isSet(String)`.
    pub fn is_set(&self, name: &str) -> bool {
        match &self.header_map {
            None => false,
            Some(map) => map
                .get(name)
                .map(|&idx| idx < self.values.len())
                .unwrap_or(false),
        }
    }

    /// Returns `true` if the column named `enum_name.to_string()` is set.
    ///
    /// Mirrors `CSVRecord.isSet(Enum<?>)`.
    pub fn is_set_enum(&self, enum_name: &dyn std::fmt::Display) -> bool {
        self.is_set(&enum_name.to_string())
    }

    // ── Consistency ───────────────────────────────────────────────────────────

    /// Returns `true` if the number of values equals the number of header
    /// columns (or if no header is defined).
    ///
    /// Mirrors `CSVRecord.isConsistent()`.
    pub fn is_consistent(&self) -> bool {
        match &self.header_map {
            None => true,
            Some(map) => map.len() == self.values.len(),
        }
    }

    // ── Size ──────────────────────────────────────────────────────────────────

    /// Returns the number of fields in this record.
    ///
    /// Mirrors `CSVRecord.size()`.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    // ── Conversions ───────────────────────────────────────────────────────────

    /// Returns a `HashMap<String, String>` mapping each header name to its value.
    ///
    /// Only columns whose header index is within the values array are included.
    /// Mirrors `CSVRecord.toMap()`.
    pub fn to_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        if let Some(ref hm) = self.header_map {
            for (name, &idx) in hm.iter() {
                if let Some(val) = self.values.get(idx) {
                    map.insert(name.clone(), val.clone());
                }
            }
        }
        map
    }

    /// Returns the field values as a `Vec<&str>`.
    ///
    /// Mirrors `CSVRecord.toList()` (returns a copy of the underlying array).
    pub fn to_list(&self) -> Vec<&str> {
        self.values.iter().map(|s| s.as_str()).collect()
    }

    /// Returns the raw field values slice.
    ///
    /// Mirrors `CSVRecord.values()`.
    pub fn values(&self) -> &[String] {
        &self.values
    }

    // ── Metadata ──────────────────────────────────────────────────────────────

    /// Returns the comment that immediately preceded this record, if any.
    ///
    /// Mirrors `CSVRecord.getComment()`.
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns this record's 1-based position within the parsed stream.
    ///
    /// Mirrors `CSVRecord.getRecordNumber()`.
    pub fn get_record_number(&self) -> u64 {
        self.record_number
    }

    /// Returns the character offset of the record start within the input.
    ///
    /// Mirrors `CSVRecord.getCharacterPosition()`.
    pub fn get_character_position(&self) -> u64 {
        self.character_position
    }

    /// Returns the byte offset of the record start within the input.
    ///
    /// Mirrors `CSVRecord.getBytePosition()`.
    pub fn get_byte_position(&self) -> u64 {
        self.byte_position
    }

    /// Returns a reference to the shared header map, if any.
    pub fn get_header_map(&self) -> Option<&HashMap<String, usize>> {
        self.header_map.as_deref()
    }

    // ── Iterator ──────────────────────────────────────────────────────────────

    /// Returns an iterator over the field values as `&str`.
    ///
    /// Mirrors Java's `Iterable<String>` implementation.
    pub fn iter(&self) -> CsvRecordIter<'_> {
        CsvRecordIter {
            values: &self.values,
            index: 0,
        }
    }
}

// ── Iterator implementation ───────────────────────────────────────────────────

/// Borrows a `CsvRecord` and iterates over its field values.
pub struct CsvRecordIter<'a> {
    values: &'a [String],
    index: usize,
}

impl<'a> Iterator for CsvRecordIter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        let val = self.values.get(self.index)?;
        self.index += 1;
        Some(val.as_str())
    }
}

impl<'a> IntoIterator for &'a CsvRecord {
    type Item = &'a str;
    type IntoIter = CsvRecordIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Consuming iterator — takes ownership and yields `String` values.
pub struct CsvRecordIntoIter {
    values: std::vec::IntoIter<String>,
}

impl Iterator for CsvRecordIntoIter {
    type Item = String;

    fn next(&mut self) -> Option<Self::Item> {
        self.values.next()
    }
}

impl IntoIterator for CsvRecord {
    type Item = String;
    type IntoIter = CsvRecordIntoIter;

    fn into_iter(self) -> Self::IntoIter {
        CsvRecordIntoIter {
            values: self.values.into_iter(),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn make_header(names: &[&str]) -> Rc<HashMap<String, usize>> {
        let map: HashMap<String, usize> = names
            .iter()
            .enumerate()
            .map(|(i, &n)| (n.to_string(), i))
            .collect();
        Rc::new(map)
    }

    fn make_record(vals: &[&str]) -> CsvRecord {
        CsvRecord::new(
            vals.iter().map(|s| s.to_string()).collect(),
            None,
            1,
            0,
            0,
            None,
        )
    }

    fn make_record_with_header(vals: &[&str], headers: &[&str]) -> CsvRecord {
        CsvRecord::new(
            vals.iter().map(|s| s.to_string()).collect(),
            None,
            1,
            0,
            0,
            Some(make_header(headers)),
        )
    }

    // ── get(index) ────────────────────────────────────────────────────────────

    #[test]
    fn get_by_valid_index() {
        let r = make_record(&["a", "b", "c"]);
        assert_eq!(r.get(0).unwrap(), "a");
        assert_eq!(r.get(1).unwrap(), "b");
        assert_eq!(r.get(2).unwrap(), "c");
    }

    #[test]
    fn get_by_out_of_bounds_index_returns_error() {
        let r = make_record(&["a", "b"]);
        assert!(r.get(5).is_err());
        let msg = r.get(5).unwrap_err().to_string();
        assert!(msg.contains("CSVRecord only has 2 values"));
    }

    // ── get_name(name) ────────────────────────────────────────────────────────

    #[test]
    fn get_by_name_returns_correct_value() {
        let r = make_record_with_header(&["alice", "30"], &["name", "age"]);
        assert_eq!(r.get_name("name").unwrap(), "alice");
        assert_eq!(r.get_name("age").unwrap(), "30");
    }

    #[test]
    fn get_by_name_unknown_column_returns_error() {
        let r = make_record_with_header(&["alice"], &["name"]);
        let err = r.get_name("missing").unwrap_err().to_string();
        assert!(err.contains("missing") || err.contains("not found"));
    }

    #[test]
    fn get_by_name_without_header_returns_error() {
        let r = make_record(&["a", "b"]);
        assert!(r.get_name("col").is_err());
        let msg = r.get_name("col").unwrap_err().to_string();
        assert!(msg.contains("No header mapping"));
    }

    // ── get_enum ──────────────────────────────────────────────────────────────

    #[derive(Debug)]
    enum Col {
        Name,
        Age,
    }

    impl std::fmt::Display for Col {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Col::Name => write!(f, "Name"),
                Col::Age => write!(f, "Age"),
            }
        }
    }

    #[test]
    fn get_enum_dispatches_to_get_name() {
        let r = make_record_with_header(&["bob", "25"], &["Name", "Age"]);
        assert_eq!(r.get_enum(&Col::Name).unwrap(), "bob");
        assert_eq!(r.get_enum(&Col::Age).unwrap(), "25");
    }

    // ── is_set ────────────────────────────────────────────────────────────────

    #[test]
    fn is_set_index_true_for_valid_index() {
        let r = make_record(&["x", "y"]);
        assert!(r.is_set_index(0));
        assert!(r.is_set_index(1));
        assert!(!r.is_set_index(2));
    }

    #[test]
    fn is_set_true_for_known_header() {
        let r = make_record_with_header(&["v"], &["col"]);
        assert!(r.is_set("col"));
        assert!(!r.is_set("other"));
    }

    #[test]
    fn is_set_false_when_no_header() {
        let r = make_record(&["v"]);
        assert!(!r.is_set("anything"));
    }

    #[test]
    fn is_set_enum_works() {
        let r = make_record_with_header(&["1", "2"], &["Name", "Age"]);
        assert!(r.is_set_enum(&Col::Name));
        assert!(r.is_set_enum(&Col::Age));
        // A name not in the header returns false
        let r2 = make_record_with_header(&["1"], &["Name"]);
        assert!(!r2.is_set_enum(&Col::Age));
    }

    // ── is_consistent ─────────────────────────────────────────────────────────

    #[test]
    fn is_consistent_true_when_counts_match() {
        let r = make_record_with_header(&["a", "b"], &["x", "y"]);
        assert!(r.is_consistent());
    }

    #[test]
    fn is_consistent_false_when_counts_differ() {
        let r = make_record_with_header(&["a"], &["x", "y"]);
        assert!(!r.is_consistent());
    }

    #[test]
    fn is_consistent_true_when_no_header() {
        let r = make_record(&["a", "b", "c"]);
        assert!(r.is_consistent());
    }

    // ── size ──────────────────────────────────────────────────────────────────

    #[test]
    fn size_returns_field_count() {
        let r = make_record(&["a", "b", "c"]);
        assert_eq!(r.size(), 3);
    }

    #[test]
    fn size_zero_for_empty_record() {
        let r = make_record(&[]);
        assert_eq!(r.size(), 0);
    }

    // ── to_map ────────────────────────────────────────────────────────────────

    #[test]
    fn to_map_returns_header_value_pairs() {
        let r = make_record_with_header(&["alice", "30"], &["name", "age"]);
        let m = r.to_map();
        assert_eq!(m.get("name").map(|s| s.as_str()), Some("alice"));
        assert_eq!(m.get("age").map(|s| s.as_str()), Some("30"));
    }

    #[test]
    fn to_map_empty_when_no_header() {
        let r = make_record(&["a", "b"]);
        assert!(r.to_map().is_empty());
    }

    // ── to_list / values ──────────────────────────────────────────────────────

    #[test]
    fn to_list_returns_all_fields() {
        let r = make_record(&["x", "y", "z"]);
        assert_eq!(r.to_list(), vec!["x", "y", "z"]);
    }

    #[test]
    fn values_returns_string_slice() {
        let r = make_record(&["p", "q"]);
        let v = r.values();
        assert_eq!(v[0], "p");
        assert_eq!(v[1], "q");
    }

    // ── metadata ──────────────────────────────────────────────────────────────

    #[test]
    fn get_comment_returns_none_by_default() {
        let r = make_record(&["a"]);
        assert!(r.get_comment().is_none());
    }

    #[test]
    fn get_comment_returns_set_comment() {
        let r = CsvRecord::new(
            vec!["val".to_string()],
            Some("# this is a comment".to_string()),
            2,
            100,
            128,
            None,
        );
        assert_eq!(r.get_comment(), Some("# this is a comment"));
    }

    #[test]
    fn get_record_number() {
        let r = CsvRecord::new(vec![], None, 7, 0, 0, None);
        assert_eq!(r.get_record_number(), 7);
    }

    #[test]
    fn get_character_position() {
        let r = CsvRecord::new(vec![], None, 1, 42, 0, None);
        assert_eq!(r.get_character_position(), 42);
    }

    #[test]
    fn get_byte_position() {
        let r = CsvRecord::new(vec![], None, 1, 0, 99, None);
        assert_eq!(r.get_byte_position(), 99);
    }

    // ── Iterator ──────────────────────────────────────────────────────────────

    #[test]
    fn iter_yields_all_values() {
        let r = make_record(&["one", "two", "three"]);
        let collected: Vec<&str> = r.iter().collect();
        assert_eq!(collected, vec!["one", "two", "three"]);
    }

    #[test]
    fn into_iter_ref_yields_str_refs() {
        let r = make_record(&["a", "b"]);
        let collected: Vec<&str> = (&r).into_iter().collect();
        assert_eq!(collected, vec!["a", "b"]);
    }

    #[test]
    fn into_iter_consuming_yields_owned_strings() {
        let r = make_record(&["x", "y"]);
        let collected: Vec<String> = r.into_iter().collect();
        assert_eq!(collected, vec!["x".to_string(), "y".to_string()]);
    }

    #[test]
    fn iter_empty_record() {
        let r = make_record(&[]);
        let collected: Vec<&str> = r.iter().collect();
        assert!(collected.is_empty());
    }

    // ── shared header map (Rc) ────────────────────────────────────────────────

    #[test]
    fn shared_header_map_can_be_cloned_across_records() {
        let header = make_header(&["a", "b", "c"]);
        let r1 = CsvRecord::new(
            vec!["1".to_string(), "2".to_string(), "3".to_string()],
            None, 1, 0, 0,
            Some(Rc::clone(&header)),
        );
        let r2 = CsvRecord::new(
            vec!["4".to_string(), "5".to_string(), "6".to_string()],
            None, 2, 10, 10,
            Some(Rc::clone(&header)),
        );
        assert_eq!(r1.get_name("b").unwrap(), "2");
        assert_eq!(r2.get_name("c").unwrap(), "6");
    }

    // ── get_header_map ────────────────────────────────────────────────────────

    #[test]
    fn get_header_map_returns_none_without_header() {
        let r = make_record(&["v"]);
        assert!(r.get_header_map().is_none());
    }

    #[test]
    fn get_header_map_returns_map_with_header() {
        let r = make_record_with_header(&["v"], &["col"]);
        let hm = r.get_header_map().unwrap();
        assert_eq!(hm.get("col"), Some(&0));
    }
}
