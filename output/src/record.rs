// SCAFFOLD STUB - replaced by t-002 record
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct CSVRecord {
    pub values: Vec<Option<String>>,
    pub header_map: Option<HashMap<String, usize>>,
    pub comment: Option<String>,
    pub record_number: i64,
    pub character_position: i64,
}

impl CSVRecord {
    pub fn new(values: Vec<Option<String>>, header_map: Option<HashMap<String, usize>>, comment: Option<String>, record_number: i64, character_position: i64) -> Self {
        CSVRecord { values, header_map, comment, record_number, character_position }
    }
    pub fn get(&self, index: usize) -> Option<&str> {
        self.values.get(index).and_then(|v| v.as_deref())
    }
}
