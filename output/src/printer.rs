use crate::error::CsvError;
use crate::format::CsvFormat;

const CR: char = '\r';
const LF: char = '\n';
const SP: char = ' ';

/// Ports Java `CSVPrinter` — prints records/values to a writer using a format.
pub struct CsvPrinter {
    out: Box<dyn std::io::Write>,
    format: CsvFormat,
    new_record: bool,
    record_count: u64,
}

impl CsvPrinter {
    /// Create a new printer writing to `out` using `format`.
    /// Emits header comments and header record if configured.
    pub fn new(out: Box<dyn std::io::Write>, format: CsvFormat) -> Result<Self, CsvError> {
        let mut printer = CsvPrinter {
            out,
            format,
            new_record: true,
            record_count: 0,
        };
        // Print header comments
        if let Some(comments) = printer.format.header_comments.clone() {
            for comment in comments {
                printer.print_comment(&comment)?;
            }
        }
        // Print header record
        if let Some(header) = printer.format.header.clone() {
            if !printer.format.skip_header_record {
                let values: Vec<Option<&str>> = header.iter().map(|s| Some(s.as_str())).collect();
                // print header without incrementing record_count
                for (i, v) in values.iter().enumerate() {
                    let mut buf = String::new();
                    printer.format.print_value(*v, &mut buf, i == 0 && printer.new_record)?;
                    printer.out.write_all(buf.as_bytes()).map_err(CsvError::Io)?;
                }
                printer.println()?;
                // header doesn't count as a data record — undo the record_count bump
                // actually Java doesn't increment recordCount for header, endOfRecord is only called in printRecord
                // println() doesn't increment. We're fine.
            }
        }
        Ok(printer)
    }

    /// Print a single value (quoted as needed). Delegates to format.print_value.
    pub fn print_value(&mut self, value: Option<&str>) -> Result<(), CsvError> {
        let mut buf = String::new();
        self.format.print_value(value, &mut buf, self.new_record)?;
        self.out.write_all(buf.as_bytes()).map_err(CsvError::Io)?;
        self.new_record = false;
        Ok(())
    }

    fn end_of_record(&mut self) -> Result<(), CsvError> {
        self.println()?;
        self.record_count += 1;
        Ok(())
    }

    /// Print a record (sequence of values) followed by the record separator.
    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<(), CsvError> {
        for v in values {
            self.print_value(*v)?;
        }
        self.end_of_record()?;
        Ok(())
    }

    /// Print multiple records where each element is a Vec of optional String values.
    pub fn print_records(&mut self, records: &[Vec<Option<String>>]) -> Result<(), CsvError> {
        for record in records {
            let refs: Vec<Option<&str>> = record.iter().map(|v| v.as_deref()).collect();
            self.print_record(&refs)?;
        }
        Ok(())
    }

    /// Print a comment line. No-op if comments are disabled in the format.
    /// Ports Java `CSVPrinter.printComment(String)`.
    pub fn print_comment(&mut self, comment: &str) -> Result<(), CsvError> {
        if self.format.comment_marker.is_none() {
            return Ok(());
        }
        let marker = self.format.comment_marker.unwrap();
        if !self.new_record {
            self.println()?;
        }
        let mut out_buf = String::new();
        out_buf.push(marker);
        out_buf.push(SP);
        let chars: Vec<char> = comment.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == CR {
                if i + 1 < chars.len() && chars[i + 1] == LF {
                    i += 1;
                }
                self.out.write_all(out_buf.as_bytes()).map_err(CsvError::Io)?;
                out_buf.clear();
                self.println()?;
                out_buf.push(marker);
                out_buf.push(SP);
            } else if c == LF {
                self.out.write_all(out_buf.as_bytes()).map_err(CsvError::Io)?;
                out_buf.clear();
                self.println()?;
                out_buf.push(marker);
                out_buf.push(SP);
            } else {
                out_buf.push(c);
            }
            i += 1;
        }
        self.out.write_all(out_buf.as_bytes()).map_err(CsvError::Io)?;
        self.println()?;
        Ok(())
    }

    /// Print the end-of-record (record separator).
    pub fn println(&mut self) -> Result<(), CsvError> {
        let mut buf = String::new();
        self.format.println(&mut buf)?;
        self.out.write_all(buf.as_bytes()).map_err(CsvError::Io)?;
        self.new_record = true;
        Ok(())
    }

    /// Flush the underlying writer.
    pub fn flush(&mut self) -> Result<(), CsvError> {
        self.out.flush().map_err(CsvError::Io)
    }

    /// Close the printer (flushes if auto-flush is set, then drops the writer).
    pub fn close(mut self) -> Result<(), CsvError> {
        if self.format.auto_flush {
            self.flush()?;
        }
        Ok(())
    }

    /// Close with explicit flush control.
    pub fn close_with_flush(mut self, flush: bool) -> Result<(), CsvError> {
        if flush || self.format.auto_flush {
            self.flush()?;
        }
        Ok(())
    }

    /// Return the format used by this printer.
    pub fn format(&self) -> &CsvFormat {
        &self.format
    }

    /// Return the number of records printed (not counting headers or comments).
    pub fn record_count(&self) -> u64 {
        self.record_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::CsvFormat;

    fn make_printer(format: CsvFormat) -> CsvPrinter {
        let buf: Vec<u8> = Vec::new();
        CsvPrinter::new(Box::new(std::io::Cursor::new(buf)), format).unwrap()
    }

    fn printer_output(printer: CsvPrinter) -> String {
        // We need a way to retrieve output. Use a helper that collects into a Vec<u8>.
        drop(printer);
        String::new() // placeholder — see test_with_buf below
    }

    /// Helper: create printer backed by a shared buffer.
    fn with_buf(format: CsvFormat) -> (CsvPrinter, std::sync::Arc<std::sync::Mutex<Vec<u8>>>) {
        // Use a writable vec via Arc<Mutex<...>>
        struct SharedVec(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl std::io::Write for SharedVec {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
        }
        let shared = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let writer = SharedVec(shared.clone());
        let printer = CsvPrinter::new(Box::new(writer), format).unwrap();
        (printer, shared)
    }

    fn get_output(shared: &std::sync::Arc<std::sync::Mutex<Vec<u8>>>) -> String {
        String::from_utf8(shared.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn test_basic_print_record() {
        let format = CsvFormat::default_format();
        let (mut printer, shared) = with_buf(format);
        printer.print_record(&[Some("a"), Some("b"), Some("c")]).unwrap();
        let out = get_output(&shared);
        assert_eq!(out, "a,b,c\r\n");
        assert_eq!(printer.record_count(), 1);
    }

    #[test]
    fn test_print_records() {
        let format = CsvFormat::default_format();
        let (mut printer, shared) = with_buf(format);
        let records = vec![
            vec![Some("A".to_string()), Some("B".to_string())],
            vec![Some("1".to_string()), Some("2".to_string())],
        ];
        printer.print_records(&records).unwrap();
        let out = get_output(&shared);
        assert_eq!(out, "A,B\r\n1,2\r\n");
        assert_eq!(printer.record_count(), 2);
    }

    #[test]
    fn test_print_comment_disabled() {
        // No comment marker — should be no-op
        let format = CsvFormat::default_format();
        let (mut printer, shared) = with_buf(format);
        printer.print_comment("this is a comment").unwrap();
        let out = get_output(&shared);
        assert_eq!(out, "");
    }

    #[test]
    fn test_print_comment_enabled() {
        let mut format = CsvFormat::default_format();
        format.comment_marker = Some('#');
        let (mut printer, shared) = with_buf(format);
        printer.print_comment("hello").unwrap();
        let out = get_output(&shared);
        assert_eq!(out, "# hello\r\n");
    }

    #[test]
    fn test_print_comment_multiline() {
        let mut format = CsvFormat::default_format();
        format.comment_marker = Some('#');
        let (mut printer, shared) = with_buf(format);
        printer.print_comment("line1\nline2").unwrap();
        let out = get_output(&shared);
        assert_eq!(out, "# line1\r\n# line2\r\n");
    }

    #[test]
    fn test_print_comment_crlf() {
        let mut format = CsvFormat::default_format();
        format.comment_marker = Some('#');
        let (mut printer, shared) = with_buf(format);
        printer.print_comment("line1\r\nline2").unwrap();
        let out = get_output(&shared);
        assert_eq!(out, "# line1\r\n# line2\r\n");
    }

    #[test]
    fn test_println() {
        let format = CsvFormat::default_format();
        let (mut printer, shared) = with_buf(format);
        printer.print_value(Some("x")).unwrap();
        printer.println().unwrap();
        let out = get_output(&shared);
        assert_eq!(out, "x\r\n");
    }

    #[test]
    fn test_header_emitted() {
        let mut format = CsvFormat::default_format();
        format.header = Some(vec!["id".to_string(), "name".to_string()]);
        let (_printer, shared) = with_buf(format);
        let out = get_output(&shared);
        assert_eq!(out, "id,name\r\n");
    }

    #[test]
    fn test_header_skipped() {
        let mut format = CsvFormat::default_format();
        format.header = Some(vec!["id".to_string(), "name".to_string()]);
        format.skip_header_record = true;
        let (_printer, shared) = with_buf(format);
        let out = get_output(&shared);
        assert_eq!(out, "");
    }

    #[test]
    fn test_header_comments_emitted() {
        let mut format = CsvFormat::default_format();
        format.comment_marker = Some('#');
        format.header_comments = Some(vec!["comment1".to_string()]);
        let (_printer, shared) = with_buf(format);
        let out = get_output(&shared);
        assert_eq!(out, "# comment1\r\n");
    }

    #[test]
    fn test_record_count() {
        let format = CsvFormat::default_format();
        let (mut printer, _shared) = with_buf(format);
        printer.print_record(&[Some("a")]).unwrap();
        printer.print_record(&[Some("b")]).unwrap();
        assert_eq!(printer.record_count(), 2);
    }

    #[test]
    fn test_escaping() {
        let format = CsvFormat::default_format();
        let (mut printer, shared) = with_buf(format);
        printer.print_record(&[Some("val with, comma"), Some("normal")]).unwrap();
        let out = get_output(&shared);
        assert_eq!(out, "\"val with, comma\",normal\r\n");
    }

    #[test]
    fn test_close_with_flush() {
        let format = CsvFormat::default_format();
        let buf: Vec<u8> = Vec::new();
        let printer = CsvPrinter::new(Box::new(std::io::Cursor::new(buf)), format).unwrap();
        printer.close_with_flush(true).unwrap();
    }

    #[test]
    fn test_null_value() {
        let format = CsvFormat::default_format();
        let (mut printer, shared) = with_buf(format);
        printer.print_record(&[Some("a"), None, Some("c")]).unwrap();
        let out = get_output(&shared);
        // None with no null_string prints empty
        assert_eq!(out, "a,,c\r\n");
    }
}
