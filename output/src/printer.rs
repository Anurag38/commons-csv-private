use crate::{CsvFormat, CsvError};

pub struct CsvPrinter<'a> {
    pub(crate) out: &'a mut String,
    pub(crate) format: CsvFormat,
    pub(crate) record_count: i64,
}

impl<'a> CsvPrinter<'a> {
    pub fn new(out: &'a mut String, format: CsvFormat) -> Result<CsvPrinter<'a>, CsvError> {
        todo!()
    }

    pub fn print(&mut self, value: Option<&str>, is_number: bool) -> Result<(), CsvError> {
        todo!()
    }

    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        todo!()
    }

    pub fn println(&mut self) -> Result<(), CsvError> {
        todo!()
    }

    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        todo!()
    }

    pub fn get_record_count(&self) -> i64 {
        todo!()
    }
}
