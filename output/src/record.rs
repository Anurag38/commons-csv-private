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
        todo!()
    }

    pub fn get_by_name(&self, name: &str) -> Result<Option<&str>, CsvError> {
        todo!()
    }

    pub fn size(&self) -> usize {
        todo!()
    }

    pub fn is_consistent(&self, header_len: usize) -> bool {
        todo!()
    }

    pub fn is_mapped(&self, name: &str) -> bool {
        todo!()
    }

    pub fn is_set_index(&self, i: usize) -> bool {
        todo!()
    }

    pub fn is_set_name(&self, name: &str) -> bool {
        todo!()
    }

    pub fn to_vec(&self) -> Vec<Option<String>> {
        todo!()
    }

    pub fn to_map(&self) -> HashMap<String, Option<String>> {
        todo!()
    }

    pub fn has_comment(&self) -> bool {
        todo!()
    }
}
