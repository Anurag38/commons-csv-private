// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! CSV record representation.
//!
//! Ported from `org.apache.commons.csv.CSVRecord` and `CSVMutableRecord`.

use std::collections::HashMap;
use std::sync::Arc;
use crate::Result;

/// A CSV record: an ordered sequence of field values with optional header mapping.
///
/// Records may be mutable (supporting `withValue`) or immutable (the default after
/// parsing). Immutability is enforced at runtime: mutable operations on an immutable
/// record return a new owned record; immutable operations on a mutable record return
/// a new immutable record.
#[derive(Debug, Clone)]
pub struct CSVRecord {
    /// Field values; `None` represents a null value (matched via `nullString`).
    values: Vec<Option<String>>,
    /// Shared header mapping: header name → column index.
    header_map: Option<Arc<HashMap<String, usize>>>,
    /// Comment attached to this record (from a preceding comment line).
    comment: Option<String>,
    /// Character position of the start of this record in the input stream.
    character_position: i64,
    /// 1-based record number.
    record_number: i64,
    /// Whether this record is mutable.
    mutable: bool,
}

impl CSVRecord {
    /// Creates a new record from raw field values, a header map, an optional comment,
    /// character position, and record number.
    pub fn new(
        values: Vec<Option<String>>,
        header_map: Option<Arc<HashMap<String, usize>>>,
        comment: Option<String>,
        character_position: i64,
        record_number: i64,
    ) -> Self {
        CSVRecord {
            values,
            header_map,
            comment,
            character_position,
            record_number,
            mutable: false,
        }
    }

    /// Returns the value at the given enum ordinal index.
    pub fn get_by_enum(&self, e: usize) -> &str {
        unimplemented!()
    }

    /// Returns the value at the given column index.
    ///
    /// # Panics
    /// Panics if `i` is out of range (mirrors Java `ArrayIndexOutOfBoundsException`).
    pub fn get(&self, i: usize) -> &str {
        unimplemented!()
    }

    /// Returns the value for the given header name, or `None` if not mapped.
    pub fn get_by_name(&self, name: &str) -> Option<&str> {
        unimplemented!()
    }

    /// Returns the character position of the start of this record in the input stream.
    pub fn character_position(&self) -> i64 {
        self.character_position
    }

    /// Returns the comment for this record, or `None` if there is none.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Returns `true` if this record has a comment.
    pub fn has_comment(&self) -> bool {
        self.comment.is_some()
    }

    /// Returns the record number (1-based).
    pub fn record_number(&self) -> i64 {
        self.record_number
    }

    /// Returns `true` if the number of fields equals the number of headers (if headers
    /// are defined), or `true` if no headers are defined.
    pub fn is_consistent(&self) -> bool {
        unimplemented!()
    }

    /// Returns `true` if the given header name is mapped to a column.
    pub fn is_mapped(&self, name: &str) -> bool {
        unimplemented!()
    }

    /// Returns `true` if the given header name is mapped and the value is non-null.
    pub fn is_set(&self, name: &str) -> bool {
        unimplemented!()
    }

    /// Returns an iterator over all field values (null values as empty string).
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.values.iter().map(|v| v.as_deref().unwrap_or(""))
    }

    /// Returns an immutable copy of this record.
    pub fn immutable(&self) -> CSVRecord {
        unimplemented!()
    }

    /// Returns a mutable copy of this record.
    pub fn mutable(&self) -> CSVRecord {
        unimplemented!()
    }

    /// Returns the number of fields in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns a `HashMap` of header name to value for this record.
    pub fn to_map(&self) -> HashMap<String, String> {
        unimplemented!()
    }

    /// Returns a new record with the value for the given header name replaced.
    ///
    /// Only valid on mutable records.
    pub fn with_value_by_name(&self, name: &str, value: &str) -> Result<CSVRecord> {
        unimplemented!()
    }

    /// Returns a new record with the value at the given index replaced.
    ///
    /// Only valid on mutable records.
    pub fn with_value(&self, index: usize, value: &str) -> Result<CSVRecord> {
        unimplemented!()
    }

    /// Returns a new record with the given comment.
    pub fn with_comment(&self, comment: &str) -> CSVRecord {
        unimplemented!()
    }
}

impl<'a> IntoIterator for &'a CSVRecord {
    type Item = &'a str;
    type IntoIter = std::iter::Map<std::slice::Iter<'a, Option<String>>, fn(&'a Option<String>) -> &'a str>;

    fn into_iter(self) -> Self::IntoIter {
        fn map_opt(v: &Option<String>) -> &str {
            v.as_deref().unwrap_or("")
        }
        self.values.iter().map(map_opt)
    }
}

impl std::fmt::Display for CSVRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        unimplemented!()
    }
}
