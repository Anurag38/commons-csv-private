use std::collections::HashMap;

/// A single CSV record, providing named and indexed access.
/// Ported from CSVRecord.java.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    pub(crate) values: Vec<Option<String>>,
    pub(crate) header_map: Option<HashMap<String, usize>>,
    pub(crate) comment: Option<String>,
    pub(crate) record_number: i64,
    pub(crate) character_position: i64,
}

impl CsvRecord {
    pub(crate) fn new(
        values: Vec<Option<String>>,
        header_map: Option<HashMap<String, usize>>,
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

    /// Get the value at the given 0-based index. Panics if out of range.
    pub fn get(&self, index: usize) -> Option<&str> {
        unimplemented!("CsvRecord::get — implemented by t-record")
    }

    /// Get the value for the named column. Returns None if not mapped.
    pub fn get_by_name(&self, name: &str) -> Option<&str> {
        unimplemented!("CsvRecord::get_by_name — implemented by t-record")
    }

    /// Number of fields in this record.
    pub fn size(&self) -> usize {
        unimplemented!("CsvRecord::size — implemented by t-record")
    }

    /// Returns the comment for this record, if any.
    pub fn comment(&self) -> Option<&str> {
        unimplemented!("CsvRecord::comment — implemented by t-record")
    }

    /// Returns true if this record has a comment.
    pub fn has_comment(&self) -> bool {
        unimplemented!("CsvRecord::has_comment — implemented by t-record")
    }

    /// Returns the 1-based record number.
    pub fn record_number(&self) -> i64 {
        unimplemented!("CsvRecord::record_number — implemented by t-record")
    }

    /// Returns the character offset in the source where this record started.
    pub fn character_position(&self) -> i64 {
        unimplemented!("CsvRecord::character_position — implemented by t-record")
    }

    /// Returns true if the header map matches the number of values.
    pub fn is_consistent(&self) -> bool {
        unimplemented!("CsvRecord::is_consistent — implemented by t-record")
    }

    /// Returns true if the named column is mapped.
    pub fn is_mapped(&self, name: &str) -> bool {
        unimplemented!("CsvRecord::is_mapped — implemented by t-record")
    }

    /// Returns true if the given index exists in this record.
    pub fn is_set(&self, index: usize) -> bool {
        unimplemented!("CsvRecord::is_set — implemented by t-record")
    }

    /// Returns true if the named column is set (mapped and in range).
    pub fn is_set_by_name(&self, name: &str) -> bool {
        unimplemented!("CsvRecord::is_set_by_name — implemented by t-record")
    }

    /// Convert this record to a Vec of optional strings.
    pub fn to_list(&self) -> Vec<Option<String>> {
        unimplemented!("CsvRecord::to_list — implemented by t-record")
    }

    /// Convert this record to a HashMap of name→value.
    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        unimplemented!("CsvRecord::to_map — implemented by t-record")
    }

    /// Returns a slice of the raw (possibly-null) values.
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }

    /// Returns an iterator over the string values (substituting empty string for None).
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.values.iter().map(|v| v.as_deref().unwrap_or(""))
    }
}
