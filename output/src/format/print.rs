use crate::constants;
use crate::format::CsvFormat;
use crate::quote_mode::QuoteMode;
use std::fmt::Write;

/// isTrimChar: same rule as Java String.trim() — char <= U+0020
#[inline]
pub fn is_trim_char(c: char) -> bool {
    c <= ' '
}

/// Trim a string the Java way (strip chars <= U+0020 from both ends).
pub fn trim_java(s: &str) -> &str {
    CsvFormat::trim_str(s)
}

/// Tests whether the next chars in `charseq` starting at `start_index` match `delimiter`.
/// `ch0` is `charseq[start_index]` (already read by caller).
fn is_delimiter(ch0: char, charseq: &str, start_index: usize, delim: &[char]) -> bool {
    if delim.is_empty() || ch0 != delim[0] {
        return false;
    }
    let chars: Vec<char> = charseq.chars().collect();
    if start_index + delim.len() > chars.len() {
        return false;
    }
    for i in 1..delim.len() {
        if chars[start_index + i] != delim[i] {
            return false;
        }
    }
    true
}

/// endsWithDelimiterPrefix: for multi-char delimiters, check if appending the delimiter
/// after charseq would cause the greedy lexer to split early.
fn ends_with_delimiter_prefix(charseq: &str, delim: &[char]) -> bool {
    if delim.len() < 2 {
        return false;
    }
    let chars: Vec<char> = charseq.chars().collect();
    let len = chars.len();
    let delim_len = delim.len();
    let start = if len >= delim_len { len - delim_len + 1 } else { 0 };
    for s in start..len {
        let mut ok = true;
        for j in 0..delim_len {
            let idx = s + j;
            let c = if idx < len { chars[idx] } else { delim[idx - len] };
            if c != delim[j] {
                ok = false;
                break;
            }
        }
        if ok {
            return true;
        }
    }
    false
}

/// Escape a single character: write `escape_char` then `c`.
fn escape_char(c: char, out: &mut String, escape: char) {
    out.push(escape);
    out.push(c);
}

/// printWithEscapes — must only be called when escape_character is set.
/// Ported directly from CSVFormat.printWithEscapes(CharSequence, Appendable).
pub fn print_with_escapes(fmt: &CsvFormat, charseq: &str, out: &mut String) {
    let escape = fmt.get_escape_char();
    let quote_set = fmt.is_quote_character_set();
    let quote = if quote_set { fmt.quote_character().unwrap() } else { '\0' };
    let comment_marker_set = fmt.is_comment_marker_set();
    let comment_char = if comment_marker_set { fmt.comment_marker().unwrap() } else { '\0' };
    let delim: Vec<char> = fmt.get_delimiter_char_array();
    let delim_len = delim.len();

    let chars: Vec<char> = charseq.chars().collect();
    let end = chars.len();
    let mut start = 0usize;
    let mut pos = 0usize;

    while pos < end {
        let c = chars[pos];
        let is_delimiter_start = is_delimiter(c, charseq, pos, &delim);
        let is_cr = c == constants::CR;
        let is_lf = c == constants::LF;
        let is_comment = comment_marker_set && pos == 0 && c == comment_char;

        if is_cr || is_lf || c == escape || (quote_set && c == quote) || is_delimiter_start || is_comment {
            // Write segment up to this char
            if pos > start {
                // append chars[start..pos]
                for &ch in &chars[start..pos] {
                    out.push(ch);
                }
            }
            let out_c = if is_lf { 'n' } else if is_cr { 'r' } else { c };
            escape_char(out_c, out, escape);
            if is_delimiter_start {
                for i in 1..delim_len {
                    pos += 1;
                    escape_char(chars[pos], out, escape);
                }
            }
            start = pos + 1;
        }
        pos += 1;
    }
    // Write final segment
    if pos > start {
        for &ch in &chars[start..pos] {
            out.push(ch);
        }
    }
}

/// printWithQuotes — must only be called when quote_character is set.
/// Ported directly from CSVFormat.printWithQuotes(Object, CharSequence, Appendable, boolean).
///
/// `is_number`: true if the original Java object was a Number (for NON_NUMERIC mode).
pub fn print_with_quotes(
    fmt: &CsvFormat,
    is_number: bool,
    charseq: &str,
    out: &mut String,
    new_record: bool,
) {
    let quote_char = fmt.quote_character().unwrap();
    let escape_char_val = if fmt.is_escape_character_set() {
        fmt.get_escape_char()
    } else {
        quote_char // default to quote char when no escape set
    };
    let quote_mode = fmt.get_quote_mode().unwrap_or(QuoteMode::MINIMAL);
    let delim: Vec<char> = fmt.get_delimiter_char_array();
    let delim_len = delim.len();
    let comment_marker_set = fmt.is_comment_marker_set();
    let comment_marker_char = if comment_marker_set { fmt.comment_marker().unwrap() } else { '\0' };

    let chars: Vec<char> = charseq.chars().collect();
    let len = chars.len();

    let mut do_quote = false;
    let mut pos = 0usize;

    match quote_mode {
        QuoteMode::ALL | QuoteMode::ALL_NON_NULL => {
            do_quote = true;
        }
        QuoteMode::NON_NUMERIC => {
            do_quote = !is_number;
        }
        QuoteMode::NONE => {
            // Use escape path
            print_with_escapes(fmt, charseq, out);
            return;
        }
        QuoteMode::MINIMAL => {
            if len == 0 {
                // empty first field on new record must be quoted
                if new_record {
                    do_quote = true;
                }
            } else {
                let c = chars[0];
                // Quote if first char is <= '#' (0x23), whitespace, or comment marker.
                // NOTE: Rust char::is_whitespace() includes U+2028/U+2029 (line/paragraph
                // separators) which Java Character.isWhitespace() does NOT. This means Rust
                // quotes those exotic chars more conservatively than Java — still valid CSV.
                if c <= constants::COMMENT
                    || c.is_whitespace()
                    || (comment_marker_set && c == comment_marker_char)
                {
                    do_quote = true;
                } else {
                    // Scan for any special char
                    while pos < len {
                        let c = chars[pos];
                        if c == constants::LF
                            || c == constants::CR
                            || c == quote_char
                            || c == escape_char_val
                            || is_delimiter(c, charseq, pos, &delim)
                        {
                            do_quote = true;
                            break;
                        }
                        pos += 1;
                    }
                    if !do_quote {
                        // Check trailing char
                        let last = chars[len - 1];
                        if is_trim_char(last) || last.is_whitespace() {
                            do_quote = true;
                        } else if ends_with_delimiter_prefix(charseq, &delim) {
                            do_quote = true;
                        }
                    }
                }
            }
            if !do_quote {
                // No quoting needed — write raw
                for &c in &chars {
                    out.push(c);
                }
                return;
            }
        }
    }

    if !do_quote {
        // No encapsulation needed
        for &c in &chars {
            out.push(c);
        }
        return;
    }

    // We need to quote: write opening quote, escape any inner quote/escape, write closing quote.
    // IMPORTANT: after the scan loop (MINIMAL mode), `pos` is at the first special char.
    // We bulk-copy chars[0..pos] (the clean prefix) and then continue from pos.
    out.push(quote_char);
    let mut start = 0usize;
    // For MINIMAL, pos already scanned to the first special char.
    // For ALL/ALL_NON_NULL/NON_NUMERIC, pos=0 — nothing pre-scanned.
    // Write the clean prefix [0..pos]:
    if pos > start {
        for &c in &chars[start..pos] {
            out.push(c);
        }
        start = pos;
    }
    // Continue from pos:
    while pos < len {
        let c = chars[pos];
        if c == quote_char || c == escape_char_val {
            // Write up to (not including) this char
            if pos > start {
                for &ch in &chars[start..pos] {
                    out.push(ch);
                }
            }
            out.push(escape_char_val);
            start = pos; // restart with matched char (it will be written below)
        }
        pos += 1;
    }
    // Write last segment
    if pos > start {
        for &c in &chars[start..pos] {
            out.push(c);
        }
    }
    out.push(quote_char);
}

/// Print a single value to `out`, handling null, delimiter prefix, and quoting/escaping.
/// Corresponds to CSVFormat.print(Object, Appendable, boolean).
///
/// `value`: the string value (already resolved from null via null_string if needed).
/// `original_is_null`: true if original Java value was null.
/// `is_number`: true if original Java object was a Number.
pub fn print_value(
    fmt: &CsvFormat,
    original_value: Option<&str>,
    is_number: bool,
    out: &mut String,
    new_record: bool,
) {
    // Append delimiter (unless first field in record)
    if !new_record {
        out.push_str(fmt.delimiter_string());
    }

    // Resolve null
    if original_value.is_none() {
        if fmt.null_string().is_none() {
            // no null_string: write empty
            // (nothing to write, already no delimiter conflict)
        } else if fmt.get_quote_mode() == Some(QuoteMode::ALL) {
            // Use the pre-computed quoted null string
            let qns = fmt.quoted_null_string().unwrap_or("");
            out.push_str(qns);
            return;
        } else {
            out.push_str(fmt.null_string().unwrap_or(""));
        }
        return;
    }

    let value = original_value.unwrap();
    // Apply trim if configured
    let trimmed_owned: String;
    let charseq = if fmt.get_trim() {
        trimmed_owned = trim_java(value).to_string();
        trimmed_owned.as_str()
    } else {
        value
    };

    // Dispatch: quote or escape
    if fmt.is_quote_character_set() {
        print_with_quotes(fmt, is_number, charseq, out, new_record);
    } else if fmt.is_escape_character_set() {
        print_with_escapes(fmt, charseq, out);
    } else {
        out.push_str(charseq);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::builder::CsvFormatBuilder;
    use crate::quote_mode::QuoteMode;

    fn fmt_default() -> CsvFormat {
        CsvFormatBuilder::new_default().build().unwrap()
    }

    fn fmt_with_quote_mode(mode: QuoteMode) -> CsvFormat {
        CsvFormatBuilder::new_default()
            .set_quote_mode_val(mode)
            .build()
            .unwrap()
    }

    fn fmt_escape_only() -> CsvFormat {
        CsvFormatBuilder::new_bare()
            .set_delimiter_char(',')
            .set_escape_char('\\')
            .build()
            .unwrap()
    }

    #[test]
    fn test_print_value_simple() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some("hello"), false, &mut out, true);
        assert_eq!(out, "hello");
    }

    #[test]
    fn test_print_value_delimiter_prefix() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some("a"), false, &mut out, true);
        print_value(&fmt, Some("b"), false, &mut out, false);
        assert_eq!(out, "a,b");
    }

    #[test]
    fn test_print_value_null_no_null_string() {
        let fmt = CsvFormatBuilder::new_default().build().unwrap();
        let mut out = String::new();
        print_value(&fmt, None, false, &mut out, true);
        assert_eq!(out, "");
    }

    #[test]
    fn test_print_value_null_with_null_string() {
        let fmt = CsvFormatBuilder::new_default()
            .set_null_string_str("NULL")
            .build()
            .unwrap();
        let mut out = String::new();
        print_value(&fmt, None, false, &mut out, true);
        assert_eq!(out, "NULL");
    }

    #[test]
    fn test_print_value_null_all_mode_uses_quoted_null() {
        let fmt = CsvFormatBuilder::new_default()
            .set_null_string_str("NULL")
            .set_quote_mode_val(QuoteMode::ALL)
            .build()
            .unwrap();
        let mut out = String::new();
        print_value(&fmt, None, false, &mut out, true);
        assert_eq!(out, "\"NULL\"");
    }

    #[test]
    fn test_minimal_quotes_when_contains_delimiter() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some("a,b"), false, &mut out, true);
        assert_eq!(out, "\"a,b\"");
    }

    #[test]
    fn test_minimal_no_quotes_plain() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some("hello"), false, &mut out, true);
        assert_eq!(out, "hello");
    }

    #[test]
    fn test_minimal_empty_first_field_quoted() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some(""), false, &mut out, true);
        assert_eq!(out, "\"\"");
    }

    #[test]
    fn test_minimal_empty_non_first_field_not_quoted() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some(""), false, &mut out, false);
        // non-first empty: delimiter + empty (no quotes needed, not new_record)
        assert_eq!(out, ",");
    }

    #[test]
    fn test_all_mode_always_quotes() {
        let fmt = fmt_with_quote_mode(QuoteMode::ALL);
        let mut out = String::new();
        print_value(&fmt, Some("hello"), false, &mut out, true);
        assert_eq!(out, "\"hello\"");
    }

    #[test]
    fn test_all_non_null_mode_quotes_non_null() {
        let fmt = fmt_with_quote_mode(QuoteMode::ALL_NON_NULL);
        let mut out = String::new();
        print_value(&fmt, Some("hello"), false, &mut out, true);
        assert_eq!(out, "\"hello\"");
    }

    #[test]
    fn test_non_numeric_mode_quotes_non_number() {
        let fmt = fmt_with_quote_mode(QuoteMode::NON_NUMERIC);
        let mut out = String::new();
        print_value(&fmt, Some("hello"), false, &mut out, true);
        assert_eq!(out, "\"hello\"");
    }

    #[test]
    fn test_non_numeric_mode_no_quotes_number() {
        let fmt = fmt_with_quote_mode(QuoteMode::NON_NUMERIC);
        let mut out = String::new();
        print_value(&fmt, Some("42"), true, &mut out, true);
        assert_eq!(out, "42");
    }

    #[test]
    fn test_minimal_quotes_lf() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some("a\nb"), false, &mut out, true);
        assert_eq!(out, "\"a\nb\"");
    }

    #[test]
    fn test_minimal_quotes_cr() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some("a\rb"), false, &mut out, true);
        assert_eq!(out, "\"a\rb\"");
    }

    #[test]
    fn test_minimal_quotes_quote_char() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some("say \"hi\""), false, &mut out, true);
        assert_eq!(out, "\"say \"\"hi\"\"\"");
    }

    #[test]
    fn test_minimal_trailing_space_quoted() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some("hello "), false, &mut out, true);
        assert_eq!(out, "\"hello \"");
    }

    #[test]
    fn test_minimal_leading_space_quoted() {
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some(" hello"), false, &mut out, true);
        assert_eq!(out, "\" hello\"");
    }

    #[test]
    fn test_escape_mode_cr_lf() {
        let fmt = fmt_escape_only();
        let mut out = String::new();
        print_with_escapes(&fmt, "a\nb\rc", &mut out);
        assert_eq!(out, "a\\nb\\rc");
    }

    #[test]
    fn test_escape_mode_delimiter() {
        let fmt = fmt_escape_only();
        let mut out = String::new();
        print_with_escapes(&fmt, "a,b", &mut out);
        assert_eq!(out, "a\\,b");
    }

    #[test]
    fn test_escape_mode_escape_char() {
        let fmt = fmt_escape_only();
        let mut out = String::new();
        print_with_escapes(&fmt, "a\\b", &mut out);
        assert_eq!(out, "a\\\\b");
    }

    #[test]
    fn test_minimal_scan_position_continues() {
        // Test the MANDATORY REVIEW FIX: after scan finds special char at position P,
        // the write loop must start from P, not 0.
        // Input: "hello,world" — scan stops at pos=5 (the comma)
        // Expected: the clean prefix "hello" is written, then quoting resumes from ','
        let fmt = fmt_default();
        let mut out = String::new();
        print_value(&fmt, Some("hello,world"), false, &mut out, true);
        // The comma causes quoting. Output should be: "hello,world"
        assert_eq!(out, "\"hello,world\"");
    }

    #[test]
    fn test_trim_java_semantics() {
        // trim_java strips chars <= U+0020
        assert_eq!(trim_java("  hello  "), "hello");
        assert_eq!(trim_java("\thello\t"), "hello");
        assert_eq!(trim_java("\x01hello\x01"), "hello");
        assert_eq!(trim_java("hello"), "hello");
        assert_eq!(trim_java("   "), "");
    }

    #[test]
    fn test_is_trim_char() {
        assert!(is_trim_char(' '));
        assert!(is_trim_char('\t'));
        assert!(is_trim_char('\n'));
        assert!(is_trim_char('\r'));
        assert!(is_trim_char('\x01'));
        assert!(!is_trim_char('a'));
        assert!(!is_trim_char('!'));
    }

    #[test]
    fn test_none_quote_mode_uses_escapes() {
        let fmt = CsvFormatBuilder::new_default()
            .set_quote_mode_val(QuoteMode::NONE)
            .set_escape_char('\\')
            .build()
            .unwrap();
        let mut out = String::new();
        print_value(&fmt, Some("a,b"), false, &mut out, true);
        // NONE mode: use escapes, not quotes
        assert_eq!(out, "a\\,b");
    }
}
