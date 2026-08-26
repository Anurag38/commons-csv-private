use crate::{CsvFormat, CsvError};

pub struct CsvPrinter<'a> {
    pub(crate) out: &'a mut String,
    pub(crate) format: CsvFormat,
    pub(crate) record_count: i64,
    new_record: bool,
}

impl<'a> CsvPrinter<'a> {
    pub fn new(out: &'a mut String, format: CsvFormat) -> Result<CsvPrinter<'a>, CsvError> {
        let fmt = format.clone();
        let has_header = fmt.header().is_some();
        let skip = fmt.skip_header_record();
        let mut printer = CsvPrinter {
            out,
            format: fmt,
            record_count: 0,
            new_record: true,
        };
        // Emit header record if set and not skipped
        if has_header && !skip {
            let header_vals: Vec<String> = printer.format.header().unwrap().clone();
            for (i, val) in header_vals.iter().enumerate() {
                printer.format.format_value(Some(val.as_str()), false, printer.out, i == 0)?;
            }
            printer.new_record = false;
            printer.println()?;
            printer.record_count += 1;
        }
        Ok(printer)
    }

    pub fn print(&mut self, value: Option<&str>, is_number: bool) -> Result<(), CsvError> {
        self.format.format_value(value, is_number, self.out, self.new_record)?;
        self.new_record = false;
        Ok(())
    }

    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        for value in values {
            self.print(*value, false)?;
        }
        self.println()?;
        self.record_count += 1;
        Ok(())
    }

    pub fn println(&mut self) -> Result<(), CsvError> {
        self.format.println(self.out);
        self.new_record = true;
        Ok(())
    }

    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        let marker = match self.format.comment_marker() {
            Some(m) => m,
            None => return Ok(()),
        };
        if !self.new_record {
            self.println()?;
        }
        self.out.push(marker);
        self.out.push(' ');
        let chars: Vec<char> = comment.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '\r' {
                if i + 1 < chars.len() && chars[i + 1] == '\n' {
                    i += 1;
                }
                self.println()?;
                self.out.push(marker);
                self.out.push(' ');
            } else if c == '\n' {
                self.println()?;
                self.out.push(marker);
                self.out.push(' ');
            } else {
                self.out.push(c);
            }
            i += 1;
        }
        self.println()?;
        Ok(())
    }

    pub fn get_record_count(&self) -> i64 {
        self.record_count
    }
}
// force recompile
