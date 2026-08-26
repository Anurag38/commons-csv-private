use std::collections::HashMap;
use std::rc::Rc;
use crate::CsvError;

#[derive(Debug, Clone)]
pub struct CsvRecord {
    pub values: Vec<Option<String>>,
    pub comment: Option<String>,
    pub record_number: i64,
    pub header_map: Option<Rc<HashMap<String, usize>>>,
}

impl CsvRecord {
    pub fn get_by_index(&self, i: usize) -> Option<&str> {
        self.values.get(i)?.as_deref()
    }

    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvError> {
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

    pub fn size(&self) -> usize {
        self.values.len()
    }

    pub fn is_consistent(&self, header_len: usize) -> bool {
        self.header_map.is_none() || header_len == self.values.len()
    }

    pub fn is_mapped(&self, name: &str) -> bool {
        self.header_map
            .as_ref()
            .map(|m| m.contains_key(name))
            .unwrap_or(false)
    }

    pub fn is_set_index(&self, i: usize) -> bool {
        i < self.values.len()
    }

    pub fn is_set_name(&self, name: &str) -> bool {
        if let Some(ref m) = self.header_map {
            if let Some(&idx) = m.get(name) {
                return idx < self.values.len();
            }
        }
        false
    }

    pub fn to_vec(&self) -> Vec<Option<String>> {
        self.values.clone()
    }

    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        let mut map = HashMap::new();
        if let Some(ref header_map) = self.header_map {
            for (key, &idx) in header_map.iter() {
                if idx < self.values.len() {
                    map.insert(key.clone(), self.values[idx].clone());
                }
            }
        }
        map
    }

    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }
}
