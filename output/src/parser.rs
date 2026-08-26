use std::collections::HashMap;
use std::rc::Rc;
use crate::{CsvFormat, CsvRecord, CsvError};

pub struct CsvParser {
    pub(crate) format: CsvFormat,
    pub(crate) input: String,
    pub(crate) header_names: Option<Vec<String>>,
    pub(crate) header_map: Option<Rc<HashMap<String, usize>>>,
    pub(crate) first_end_of_line: Option<String>,
    pub(crate) header_comment: Option<String>,
    pub(crate) trailer_comment: Option<String>,
}

pub fn parse_str(input: &str, format: &CsvFormat) -> Result<CsvParser, CsvError> {
    Err(CsvError::IllegalState("Parser not yet implemented".to_string()))
}

impl CsvParser {
    pub fn records(&mut self) -> Result<Vec<CsvRecord>, CsvError> {
        todo!()
    }

    pub fn header_names(&self) -> Option<Vec<String>> {
        todo!()
    }

    pub fn header_map(&self) -> Option<Rc<HashMap<String, usize>>> {
        todo!()
    }

    pub fn get_first_end_of_line(&self) -> Option<String> {
        todo!()
    }

    pub fn get_header_comment(&self) -> Option<String> {
        todo!()
    }

    pub fn get_trailer_comment(&self) -> Option<String> {
        todo!()
    }
}
