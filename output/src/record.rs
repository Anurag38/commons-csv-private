use std::collections::HashMap;

/// A single CSV record — analog of Java's CSVRecord.
#[derive(Debug, Clone)]
pub struct CsvRecord {
    /// Field values in column order. `None` represents a null field.
    pub values: Vec<Option<String>>,
    /// Optional mapping from header name to column index.
    pub header_map: Option<HashMap<String, usize>>,
    /// 1-based record number.
    pub record_number: u64,
    /// Character offset of the start of this record in the input.
    pub char_offset: u64,
    /// Optional comment attached to this record.
    pub comment: Option<String>,
}

impl CsvRecord {
    /// Returns the number of fields in this record.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns true if this record has no fields.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Returns the value at the given column index, or `None` if out of range.
    pub fn get(&self, index: usize) -> Option<&Option<String>> {
        self.values.get(index)
    }

    /// Returns the value for the given header name, if the header map is set.
    pub fn get_by_name(&self, name: &str) -> Option<&Option<String>> {
        let map = self.header_map.as_ref()?;
        let idx = map.get(name)?;
        self.values.get(*idx)
    }
}
