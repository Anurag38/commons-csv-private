// SCAFFOLD STUB - replaced by t-003 printer
use crate::error::CsvError;
use crate::format::CSVFormat;

pub struct CSVPrinter {
    pub(crate) format: CSVFormat,
    pub(crate) out: String,
}

impl CSVPrinter {
    pub fn new(format: CSVFormat) -> Self {
        CSVPrinter { format, out: String::new() }
    }
    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        self.format.print_record(&mut self.out, values);
        Ok(())
    }
    pub fn get_out(&self) -> &str { &self.out }
    pub fn flush(&mut self) -> Result<(), CsvError> { Ok(()) }
    pub fn close(&mut self) -> Result<(), CsvError> { Ok(()) }
}
