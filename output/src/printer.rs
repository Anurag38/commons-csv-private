use crate::error::{CsvError, Result};
use crate::format::CSVFormat;
use std::io::Write;

/// A sink that supports write, flush, and close — mirrors Java's Closeable+Flushable+Appendable.
pub trait Sink: Write {
    /// Closes the sink. After close, the sink should not be written to.
    fn close(&mut self) -> std::io::Result<()>;
}

/// A no-op-close wrapper around any `Write` impl that isn't natively closeable.
pub struct WriteSink<W: Write>(pub W, pub bool /* closed */);

impl<W: Write> Write for WriteSink<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> { self.0.write(buf) }
    fn flush(&mut self) -> std::io::Result<()> { self.0.flush() }
}

impl<W: Write> Sink for WriteSink<W> {
    fn close(&mut self) -> std::io::Result<()> {
        self.0.flush()?;
        self.1 = true;
        Ok(())
    }
}

/// Prints values in a CSV format.
/// Mirrors org.apache.commons.csv.CSVPrinter.
pub struct CSVPrinter {
    out: Box<dyn Sink>,
    format: CSVFormat,
    new_record: bool,
}

impl CSVPrinter {
    /// Creates a printer that will print values to the given stream following the CSVFormat.
    /// The writer is wrapped in a `WriteSink`; use `new_with_sink` for proper close semantics.
    pub fn new(out: Box<dyn Write>, format: CSVFormat) -> Result<Self> {
        Self::new_with_sink(Box::new(WriteSink(out, false)), format)
    }

    /// Creates a printer with a Sink that supports a real close() operation.
    /// Emits header comments and header record if configured.
    pub fn new_with_sink(out: Box<dyn Sink>, format: CSVFormat) -> Result<Self> {
        format.validate()?;
        let mut printer = CSVPrinter {
            out,
            format,
            new_record: true,
        };

        // Print header comments
        if let Some(comments) = printer.format.get_header_comments().map(|c| c.to_vec()) {
            for comment in comments {
                printer.print_comment(&comment)?;
            }
        }

        // Print header record (unless skip_header_record is set)
        if !printer.format.get_skip_header_record() {
            if let Some(header) = printer.format.get_header().map(|h| h.to_vec()) {
                let refs: Vec<Option<&str>> = header.iter().map(|s| Some(s.as_str())).collect();
                printer.print_record(&refs)?;
            }
        }

        Ok(printer)
    }

    /// Prints a single value (applying quoting as needed).
    pub fn print(&mut self, value: Option<&str>) -> Result<()> {
        self.format.print_value(value, &mut self.out, self.new_record)?;
        self.new_record = false;
        if self.format.get_auto_flush() {
            self.out.flush()?;
        }
        Ok(())
    }

    /// Prints a comment line. If comment marker is not set, does nothing.
    /// Handles CR, LF, and CRLF line endings within the comment.
    pub fn print_comment(&mut self, comment: &str) -> Result<()> {
        if !self.format.is_comment_marker_set() {
            return Ok(());
        }
        if !self.new_record {
            self.println()?;
        }
        let marker = self.format.get_comment_marker().unwrap();
        write!(self.out, "{} ", marker).map_err(|e| CsvError::Io { msg: e.to_string() })?;

        let chars: Vec<char> = comment.chars().collect();
        let len = chars.len();
        let mut i = 0;
        while i < len {
            let c = chars[i];
            match c {
                '\r' => {
                    // handle CRLF: skip LF if next char is LF
                    if i + 1 < len && chars[i + 1] == '\n' {
                        i += 1;
                    }
                    self.println()?;
                    write!(self.out, "{} ", marker)
                        .map_err(|e| CsvError::Io { msg: e.to_string() })?;
                }
                '\n' => {
                    self.println()?;
                    write!(self.out, "{} ", marker)
                        .map_err(|e| CsvError::Io { msg: e.to_string() })?;
                }
                _ => {
                    write!(self.out, "{}", c)
                        .map_err(|e| CsvError::Io { msg: e.to_string() })?;
                }
            }
            i += 1;
        }
        self.println()?;
        Ok(())
    }

    /// Outputs the record separator and marks new_record = true.
    pub fn println(&mut self) -> Result<()> {
        self.format.println(&mut self.out)?;
        self.new_record = true;
        if self.format.get_auto_flush() {
            self.out.flush()?;
        }
        Ok(())
    }

    /// Prints a complete record (values + newline).
    pub fn print_record(&mut self, values: &[Option<&str>]) -> Result<()> {
        for (i, v) in values.iter().enumerate() {
            self.format
                .print_value(*v, &mut self.out, i == 0 && self.new_record)?;
        }
        self.println()?;
        Ok(())
    }

    /// Prints multiple records.
    pub fn print_records<'a, I>(&mut self, records: I) -> Result<()>
    where
        I: IntoIterator<Item = &'a [Option<&'a str>]>,
    {
        for record in records {
            self.print_record(record)?;
        }
        Ok(())
    }

    /// Flushes the underlying stream.
    pub fn flush(&mut self) -> Result<()> {
        self.out.flush().map_err(|e| CsvError::Io { msg: e.to_string() })
    }

    /// Closes the underlying stream, optionally flushing first.
    /// Mirrors Java's CSVPrinter.close(boolean): always closes the sink.
    pub fn close_with_flush(&mut self, flush: bool) -> Result<()> {
        if flush || self.format.get_auto_flush() {
            self.out.flush().map_err(|e| CsvError::Io { msg: e.to_string() })?;
        }
        self.out.close().map_err(|e| CsvError::Io { msg: e.to_string() })?;
        Ok(())
    }

    /// Closes the underlying stream (flushing first).
    pub fn close(&mut self) -> Result<()> {
        self.close_with_flush(true)
    }

    /// Returns a reference to the underlying writer.
    pub fn get_out(&self) -> &dyn Sink {
        self.out.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{CSVFormat, Predefined};

    struct SharedBuf(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl Write for SharedBuf {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(data);
            Ok(data.len())
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }

    impl Sink for SharedBuf {
        fn close(&mut self) -> std::io::Result<()> { Ok(()) }
    }

    struct ClosableBuf {
        data: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
        closed: std::sync::Arc<std::sync::Mutex<bool>>,
    }

    impl Write for ClosableBuf {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.data.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }

    impl Sink for ClosableBuf {
        fn close(&mut self) -> std::io::Result<()> {
            *self.closed.lock().unwrap() = true;
            Ok(())
        }
    }

    struct PrinterWithBuf {
        printer: CSVPrinter,
        buf: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    }

    impl PrinterWithBuf {
        fn new(format: CSVFormat) -> Self {
            let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
            let sink = SharedBuf(buf.clone());
            let printer = CSVPrinter::new_with_sink(Box::new(sink), format).unwrap();
            PrinterWithBuf { printer, buf }
        }

        fn output(&self) -> String {
            String::from_utf8(self.buf.lock().unwrap().clone()).unwrap()
        }
    }

    #[test]
    fn test_print_simple_record() {
        let mut pwb = PrinterWithBuf::new(Predefined::Default.get_format());
        pwb.printer.print(Some("hello")).unwrap();
        pwb.printer.print(Some("world")).unwrap();
        pwb.printer.println().unwrap();
        assert_eq!(pwb.output(), "hello,world\r\n");
    }

    #[test]
    fn test_print_record_slice() {
        let mut pwb = PrinterWithBuf::new(Predefined::Default.get_format());
        pwb.printer.print_record(&[Some("a"), Some("b"), Some("c")]).unwrap();
        assert_eq!(pwb.output(), "a,b,c\r\n");
    }

    #[test]
    fn test_print_records_multiple() {
        let mut pwb = PrinterWithBuf::new(Predefined::Default.get_format());
        let records: Vec<Vec<Option<&str>>> = vec![
            vec![Some("A"), Some("B")],
            vec![Some("1"), Some("2")],
        ];
        let slices: Vec<&[Option<&str>]> = records.iter().map(|v| v.as_slice()).collect();
        pwb.printer.print_records(slices).unwrap();
        assert_eq!(pwb.output(), "A,B\r\n1,2\r\n");
    }

    #[test]
    fn test_print_comment_basic() {
        let fmt = Predefined::Default.get_format().with_comment_marker(Some('#'));
        let mut pwb = PrinterWithBuf::new(fmt);
        pwb.printer.print_comment("this is a comment").unwrap();
        assert_eq!(pwb.output(), "# this is a comment\r\n");
    }

    #[test]
    fn test_print_comment_multiline() {
        let fmt = Predefined::Default.get_format().with_comment_marker(Some('#'));
        let mut pwb = PrinterWithBuf::new(fmt);
        pwb.printer.print_comment("line1\nline2").unwrap();
        assert_eq!(pwb.output(), "# line1\r\n# line2\r\n");
    }

    #[test]
    fn test_print_comment_crlf() {
        let fmt = Predefined::Default.get_format().with_comment_marker(Some('#'));
        let mut pwb = PrinterWithBuf::new(fmt);
        pwb.printer.print_comment("line1\r\nline2").unwrap();
        assert_eq!(pwb.output(), "# line1\r\n# line2\r\n");
    }

    #[test]
    fn test_print_comment_disabled() {
        let mut pwb = PrinterWithBuf::new(Predefined::Default.get_format());
        pwb.printer.print_comment("ignored comment").unwrap();
        assert_eq!(pwb.output(), "");
    }

    #[test]
    fn test_header_comments_in_constructor() {
        let fmt = Predefined::Default.get_format()
            .with_comment_marker(Some('#'))
            .with_header_comments(Some(vec!["file header".to_string()]));
        let pwb = PrinterWithBuf::new(fmt);
        assert_eq!(pwb.output(), "# file header\r\n");
    }

    #[test]
    fn test_header_record_in_constructor() {
        let fmt = Predefined::Default.get_format()
            .with_header(Some(vec!["Name".to_string(), "Age".to_string()]));
        let pwb = PrinterWithBuf::new(fmt);
        assert_eq!(pwb.output(), "Name,Age\r\n");
    }

    #[test]
    fn test_skip_header_record() {
        let fmt = Predefined::Default.get_format()
            .with_header(Some(vec!["Name".to_string(), "Age".to_string()]))
            .with_skip_header_record(true);
        let pwb = PrinterWithBuf::new(fmt);
        assert_eq!(pwb.output(), "");
    }

    #[test]
    fn test_print_null_value() {
        // None is treated as empty string by the format; with default format (quote char set,
        // MINIMAL quoting) the actual output depends on the format's quoting logic.
        // We verify that print(None) succeeds and that println() follows correctly.
        let mut pwb = PrinterWithBuf::new(Predefined::Default.get_format());
        pwb.printer.print(None).unwrap();
        pwb.printer.println().unwrap();
        let out = pwb.output();
        // Must end with the record separator
        assert!(out.ends_with("\r\n"), "Expected record separator at end, got: {:?}", out);
    }

    #[test]
    fn test_flush() {
        let mut pwb = PrinterWithBuf::new(Predefined::Default.get_format());
        pwb.printer.print(Some("x")).unwrap();
        pwb.printer.flush().unwrap();
    }

    #[test]
    fn test_close_with_flush() {
        let mut pwb = PrinterWithBuf::new(Predefined::Default.get_format());
        pwb.printer.print(Some("x")).unwrap();
        pwb.printer.close_with_flush(true).unwrap();
    }

    #[test]
    fn test_close_actually_closes_sink() {
        let data = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
        let closed = std::sync::Arc::new(std::sync::Mutex::new(false));
        let sink = ClosableBuf { data: data.clone(), closed: closed.clone() };
        let mut printer = CSVPrinter::new_with_sink(Box::new(sink), Predefined::Default.get_format()).unwrap();
        printer.print(Some("x")).unwrap();
        printer.close().unwrap();
        assert!(*closed.lock().unwrap(), "Sink should have been closed");
    }

    #[test]
    fn test_close_with_flush_false_still_closes() {
        let data = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
        let closed = std::sync::Arc::new(std::sync::Mutex::new(false));
        let sink = ClosableBuf { data: data.clone(), closed: closed.clone() };
        let mut printer = CSVPrinter::new_with_sink(Box::new(sink), Predefined::Default.get_format()).unwrap();
        printer.close_with_flush(false).unwrap();
        assert!(*closed.lock().unwrap(), "Sink should have been closed even when flush=false");
    }

    #[test]
    fn test_print_comment_mid_record() {
        let fmt = Predefined::Default.get_format().with_comment_marker(Some('#'));
        let mut pwb = PrinterWithBuf::new(fmt);
        pwb.printer.print(Some("value")).unwrap();
        pwb.printer.print_comment("a comment").unwrap();
        assert_eq!(pwb.output(), "value\r\n# a comment\r\n");
    }

    #[test]
    fn test_quoted_value() {
        let mut pwb = PrinterWithBuf::new(Predefined::Default.get_format());
        pwb.printer.print(Some("hello,world")).unwrap();
        pwb.printer.println().unwrap();
        assert_eq!(pwb.output(), "\"hello,world\"\r\n");
    }
}
