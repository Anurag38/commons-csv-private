// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! CSV record representation.
//!
//! Ported from `org.apache.commons.csv.CSVRecord` and `CSVMutableRecord`.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// A CSV record: an ordered sequence of field values with optional header mapping.
///
/// Records may be mutable or immutable. Immutable records return mutable copies
/// from `with_value`/`with_comment`; mutable records mutate in-place and return self.
#[derive(Debug, Clone)]
pub struct CSVRecord {
    /// Field values; `None` represents a null value (matched via `nullString`).
    values: Vec<Option<String>>,
    /// Shared header mapping: header name → column index (original-case keys).
    header_map: Option<Arc<HashMap<String, usize>>>,
    /// Comment attached to this record (from a preceding comment line).
    comment: Option<String>,
    /// Character position of the start of this record in the input stream.
    character_position: i64,
    /// 1-based record number.
    record_number: i64,
    /// Whether this record is mutable.
    mutable: bool,
    /// Whether header name lookups should be case-insensitive.
    ignore_case: bool,
}

impl CSVRecord {
    /// Creates a new immutable record.
    pub fn new(
        values: Vec<Option<String>>,
        header_map: Option<Arc<HashMap<String, usize>>>,
        comment: Option<String>,
        character_position: i64,
        record_number: i64,
        ignore_case: bool,
    ) -> Self {
        CSVRecord {
            values,
            header_map,
            comment,
            character_position,
            record_number,
            mutable: false,
            ignore_case,
        }
    }

    // ──────────────────── internal helpers ────────────────────

    /// Look up `name` in the header map, optionally case-insensitively.
    fn lookup_index(&self, name: &str) -> Option<usize> {
        let map = self.header_map.as_ref()?;
        if let Some(&idx) = map.get(name) {
            return Some(idx);
        }
        if self.ignore_case {
            for (k, &idx) in map.iter() {
                if k.eq_ignore_ascii_case(name) {
                    return Some(idx);
                }
            }
        }
        None
    }

    // ──────────────────── accessors ────────────────────

    /// Returns the value at the given column index.
    ///
    /// # Panics
    /// Panics if `i` is out of range (mirrors Java `ArrayIndexOutOfBoundsException`).
    pub fn get(&self, i: usize) -> Option<&str> {
        self.values[i].as_deref()
    }

    /// Returns the raw `Option<&str>` at the given column index without bounds-panicking.
    pub fn get_opt(&self, i: usize) -> Option<Option<&str>> {
        self.values.get(i).map(|v| v.as_deref())
    }

    /// Returns the value for the given header name.
    ///
    /// # Errors (via panic matching Java behaviour)
    /// - Panics with an `IllegalStateException`-style message when no header mapping was set.
    /// - Panics with an `IllegalArgumentException`-style message when `name` is not in
    ///   the mapping, or when the resolved index is out of range.
    pub fn get_by_name(&self, name: &str) -> Option<&str> {
        let map = self.header_map.as_ref().unwrap_or_else(|| {
            panic!("No header mapping was specified, the record values can't be accessed by name")
        });
        let idx = self.lookup_index(name).unwrap_or_else(|| {
            let keys: Vec<&str> = map.keys().map(|s| s.as_str()).collect();
            let keys_str = format!("[{}]", keys.join(", "));
            panic!(
                "Mapping for {} not found, expected one of {}",
                name, keys_str
            );
        });
        if idx >= self.values.len() {
            panic!(
                "Index for header '{}' is {} but CSVRecord only has {} values!",
                name,
                idx,
                self.values.len()
            );
        }
        self.values[idx].as_deref()
    }

    /// Returns the value at the given enum (via `Display`) column name.
    pub fn get_by_enum<E: fmt::Display>(&self, e: &E) -> Option<&str> {
        self.get_by_name(&e.to_string())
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

    /// Returns `true` if no header mapping was set, or the mapping size equals the
    /// number of values (mirrors Java `isConsistent`).
    pub fn is_consistent(&self) -> bool {
        match &self.header_map {
            None => true,
            Some(m) => m.len() == self.values.len(),
        }
    }

    /// Returns `true` if the given header name is mapped to a column.
    pub fn is_mapped(&self, name: &str) -> bool {
        self.lookup_index(name).is_some()
    }

    /// Returns `true` if the given header name is mapped and the index is within the
    /// values bounds (mirrors Java `isSet`).
    pub fn is_set(&self, name: &str) -> bool {
        self.lookup_index(name)
            .map(|idx| idx < self.values.len())
            .unwrap_or(false)
    }

    /// Returns the number of fields in this record.
    pub fn size(&self) -> usize {
        self.values.len()
    }

    /// Returns `true` if this record is mutable.
    pub fn is_mutable(&self) -> bool {
        self.mutable
    }

    // ──────────────────── mutation / copy ────────────────────

    /// Returns a mutable copy of this record (or `self` if already mutable).
    pub fn mutable(self) -> CSVRecord {
        if self.mutable {
            self
        } else {
            CSVRecord {
                mutable: true,
                ..self
            }
        }
    }

    /// Returns an immutable copy of this record (or `self` if already immutable).
    pub fn immutable(self) -> CSVRecord {
        if !self.mutable {
            self
        } else {
            CSVRecord {
                mutable: false,
                ..self
            }
        }
    }

    /// Returns a record with the value at `index` replaced by `value`.
    ///
    /// If immutable → returns a new mutable copy with the change applied.
    /// If already mutable → mutates in place and returns self.
    pub fn with_value(mut self, index: usize, value: Option<String>) -> CSVRecord {
        let mut r = if self.mutable { self } else { CSVRecord { mutable: true, ..self } };
        r.values[index] = value;
        r
    }

    /// Returns a record with the value for header `name` replaced by `value`.
    ///
    /// Panics (same rules as `get_by_name`) if the mapping is missing or `name` is unknown.
    pub fn with_value_by_name(mut self, name: &str, value: Option<String>) -> CSVRecord {
        let idx = {
            let map = self.header_map.as_ref().unwrap_or_else(|| {
                panic!("No header mapping was specified, the record values can't be accessed by name")
            });
            self.lookup_index(name).unwrap_or_else(|| {
                let keys: Vec<&str> = map.keys().map(|s| s.as_str()).collect();
                panic!("Mapping for {} not found, expected one of {:?}", name, keys);
            })
        };
        let mut r = if self.mutable { self } else { CSVRecord { mutable: true, ..self } };
        r.values[idx] = value;
        r
    }

    /// Returns a record with the comment set.
    pub fn with_comment(mut self, comment: Option<String>) -> CSVRecord {
        let mut r = if self.mutable { self } else { CSVRecord { mutable: true, ..self } };
        r.comment = comment;
        r
    }

    // ──────────────────── map helpers ────────────────────

    /// Puts all (header → value) entries into `map` for columns within bounds.
    pub fn put_in(&self, map: &mut HashMap<String, String>) {
        if let Some(hm) = &self.header_map {
            for (key, &idx) in hm.iter() {
                if idx < self.values.len() {
                    let v = self.values[idx].clone().unwrap_or_default();
                    map.insert(key.clone(), v);
                }
            }
        }
    }

    /// Returns a new `HashMap` with all header→value pairs for this record.
    pub fn to_map(&self) -> HashMap<String, String> {
        let mut m = HashMap::new();
        if let Some(hm) = &self.header_map {
            for (key, &idx) in hm.iter() {
                if idx < self.values.len() {
                    m.insert(key.clone(), self.values[idx].clone().unwrap_or_default());
                }
            }
        }
        m
    }

    // ──────────────────── iterators ────────────────────

    /// Returns an iterator over all field values (`None` as empty string).
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> {
        self.values.iter().map(|v| v.as_deref())
    }

    /// Raw access to the values slice (for the parser).
    pub fn values(&self) -> &[Option<String>] {
        &self.values
    }
}

impl<'a> IntoIterator for &'a CSVRecord {
    type Item = Option<&'a str>;
    type IntoIter = std::iter::Map<
        std::slice::Iter<'a, Option<String>>,
        fn(&'a Option<String>) -> Option<&'a str>,
    >;

    fn into_iter(self) -> Self::IntoIter {
        fn map_opt(v: &Option<String>) -> Option<&str> {
            v.as_deref()
        }
        self.values.iter().map(map_opt)
    }
}

impl fmt::Display for CSVRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Matches Java: CSVRecord [comment=..., mapping=..., recordNumber=..., values=[...]]
        let comment_str = self.comment.as_deref().unwrap_or("null");
        let mapping_str = match &self.header_map {
            Some(m) => {
                let mut pairs: Vec<String> =
                    m.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
                pairs.sort();
                format!("{{{}}}", pairs.join(", "))
            }
            None => "null".to_string(),
        };
        let values_str = self
            .values
            .iter()
            .map(|v| v.as_deref().unwrap_or("null").to_string())
            .collect::<Vec<_>>()
            .join(", ");
        write!(
            f,
            "CSVRecord [comment={}, mapping={}, recordNumber={}, values=[{}]]",
            comment_str, mapping_str, self.record_number, values_str
        )
    }
}
