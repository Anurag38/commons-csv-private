// Module registry — all modules registered here.
// Only the scaffold task edits this file.

pub mod constants;
pub mod duplicate_header_mode;
pub mod error;
pub mod format;
pub mod lexer;
pub mod parser;
pub mod printer;
pub mod quote_mode;
pub mod reader;
pub mod record;
pub mod token;

// Public API re-exports
pub use duplicate_header_mode::DuplicateHeaderMode;
pub use error::CsvError;
pub use format::{Builder as FormatBuilder, CsvFormat};
pub use parser::{CsvParser, Headers, ParserBuilder};
pub use printer::CsvPrinter;
pub use quote_mode::QuoteMode;
pub use record::CsvRecord;
pub use token::{Token, TokenType};
