#![forbid(unsafe_code)]

pub mod constants;
pub mod duplicate_header_mode;
pub mod error;
pub mod ext_reader;
pub mod format;
pub mod lexer;
pub mod parser;
pub mod printer;
pub mod quote_mode;
pub mod record;
pub mod token;

// Re-export the public surface.
pub use duplicate_header_mode::DuplicateHeaderMode;
pub use error::{CsvError, CsvResult};
pub use format::{CSVFormat, CSVFormatBuilder, Predefined};
pub use parser::{CSVParser, CSVParserBuilder};
pub use printer::CSVPrinter;
pub use quote_mode::QuoteMode;
pub use record::CSVRecord;
pub use token::{Token, TokenType};
