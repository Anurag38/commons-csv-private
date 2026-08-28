// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! Apache Commons CSV port to Rust.
//!
//! Provides reading and writing of CSV files in various standard formats.

pub mod constants;
pub mod quote_mode;
pub mod format;
pub mod record;
pub mod reader;
pub mod token;
pub mod lexer;
pub mod parser;
pub mod printer;

pub use quote_mode::QuoteMode;
pub use format::CSVFormat;
pub use record::CSVRecord;
pub use parser::CSVParser;
pub use printer::CSVPrinter;

use std::fmt;
use std::io;

/// Error type for CSV operations.
#[derive(Debug)]
pub enum CsvError {
    /// An I/O error occurred.
    Io(io::Error),
    /// A format validation error.
    InvalidFormat(String),
    /// A parse error.
    Parse(String),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::Io(e) => write!(f, "I/O error: {}", e),
            CsvError::InvalidFormat(msg) => write!(f, "Invalid format: {}", msg),
            CsvError::Parse(msg) => write!(f, "Parse error: {}", msg),
        }
    }
}

impl std::error::Error for CsvError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CsvError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for CsvError {
    fn from(e: io::Error) -> Self {
        CsvError::Io(e)
    }
}

/// A specialized Result type for CSV operations.
pub type Result<T> = std::result::Result<T, CsvError>;
