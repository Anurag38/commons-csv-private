//! A std-only Rust port of [Apache Commons CSV](https://commons.apache.org/proper/commons-csv/)
//! (`org.apache.commons.csv`).
//!
//! This crate reproduces the observable behavior of the Java library as closely as possible.
//! **Java is the single source of truth** for observable behavior; any divergence from the
//! Java reference is considered a bug in this port.
//!
//! # Public surface
//!
//! | Item | Description |
//! |------|-------------|
//! | [`CsvFormat`] / [`FormatBuilder`] | Format configuration (delimiter, quoting, headers, …) |
//! | [`CsvRecord`] | A single parsed CSV record (row) |
//! | [`CsvParser`] | Iterator-based CSV reader / parser |
//! | [`CsvPrinter`] | CSV writer / printer |
//! | [`QuoteMode`] | Controls when fields are quoted on output |
//! | [`DuplicateHeaderMode`] | Policy for duplicate column headers |
//! | [`CsvError`] / [`Result`] | Error type and `Result` alias for this crate |
//!
//! Lexer and reader internals ([`Lexer`], [`ExtendedBufferedReader`], [`Token`], [`TokenType`])
//! are also re-exported for advanced use-cases but are not part of the stable public API.

pub mod constants;
pub mod quote_mode;
pub mod duplicate_header_mode;
pub mod error;
pub mod token;
pub mod reader;
pub mod lexer;
pub mod format;
pub mod record;
pub mod parser;
pub mod printer;

/// The quoting strategy applied when writing CSV fields.
pub use quote_mode::QuoteMode;
/// Policy controlling how duplicate column headers are handled during parsing.
pub use duplicate_header_mode::DuplicateHeaderMode;
/// Error type ([`CsvError`]) and convenience [`Result`] alias for this crate.
pub use error::{CsvError, Result};
/// Low-level lexer token ([`Token`]) and its kind ([`TokenType`]), used by the parser internals.
pub use token::{Token, TokenType};
/// Format descriptor ([`CsvFormat`]) and its fluent [`FormatBuilder`] for constructing formats.
pub use format::{CsvFormat, Builder as FormatBuilder};
/// A single parsed CSV record; provides field access by index or header name.
pub use record::CsvRecord;
/// Streaming CSV parser; implements `Iterator<Item = Result<CsvRecord>>`.
pub use parser::CsvParser;
/// CSV writer that formats and writes records according to a [`CsvFormat`].
pub use printer::CsvPrinter;
/// Buffered reader with character-level peek/push-back, mirroring Java's `ExtendedBufferedReader`.
pub use reader::ExtendedBufferedReader;
/// Tokenizing lexer that breaks a character stream into [`Token`]s for the parser.
pub use lexer::Lexer;
