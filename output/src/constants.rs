// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements. See the NOTICE file for details.
// SPDX-License-Identifier: Apache-2.0

//! Constants for the commons_csv crate.
//!
//! Ported from `org.apache.commons.csv.Constants`.

pub const BACKSLASH: char = '\\';

pub const BACKSPACE: char = '\x08';

pub const COMMA: char = ',';

/// Starts a comment; the remainder of the line is the comment.
pub const COMMENT: char = '#';

pub const CR: char = '\r';

/// RFC 4180 defines line breaks as CRLF.
pub const CRLF: &str = "\r\n";

pub const DOUBLE_QUOTE_CHAR: char = '"';

pub const EMPTY: &str = "";

/// The end of stream symbol.
pub const END_OF_STREAM: i32 = -1;

pub const FF: char = '\x0C';

pub const LF: char = '\n';

/// Unicode line separator.
pub const LINE_SEPARATOR: &str = "\u{2028}";

/// Unicode next line.
pub const NEXT_LINE: &str = "\u{0085}";

/// Unicode paragraph separator.
pub const PARAGRAPH_SEPARATOR: &str = "\u{2029}";

pub const PIPE: char = '|';

/// ASCII record separator (decimal 30).
pub const RS: char = '\x1E';

pub const SP: char = ' ';

pub const TAB: char = '\t';

/// Undefined state for the lookahead char.
pub const UNDEFINED: i32 = -2;

/// ASCII unit separator (decimal 31).
pub const US: char = '\x1F';
