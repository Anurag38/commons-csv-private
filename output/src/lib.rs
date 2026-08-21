//! Apache Commons CSV — Rust port
//!
//! Crate name: `commons_csv`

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

// --- Public re-exports ---

pub use duplicate_header_mode::DuplicateHeaderMode;
pub use error::{CsvError, CsvResult};
pub use format::{CsvFormat, CsvFormatBuilder};
pub use lexer::Lexer;
pub use parser::CsvParser;
pub use printer::CsvPrinter;
pub use quote_mode::QuoteMode;
pub use reader::ExtendedBufferedReader;
pub use record::CsvRecord;
pub use token::{Token, TokenType};
