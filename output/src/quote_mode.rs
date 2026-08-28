// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! Defines quoting behavior when printing.
//!
//! Ported from `org.apache.commons.csv.QuoteMode`.

/// Defines quoting behavior when printing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuoteMode {
    /// Quotes all fields.
    ALL,

    /// Quotes all non-null fields.
    ALL_NON_NULL,

    /// Quotes fields which contain special characters such as the field delimiter,
    /// quote character or any of the characters in the line separator string.
    MINIMAL,

    /// Quotes all non-numeric fields.
    NON_NUMERIC,

    /// Never quotes fields. When the delimiter occurs in data, the printer prefixes
    /// it with the escape character. If the escape character is not set, format
    /// validation throws an exception.
    NONE,
}
