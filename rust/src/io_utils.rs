// Port of org.apache.commons.io.IOUtils — only the subset used by Lexer and
// ExtendedBufferedReader.
//
// Java reference: commons-io IOUtils.EOF = -1
// Both consumers use EOF exclusively as an end-of-stream sentinel returned by
// Reader.read() / Reader.read(char[], int, int).

/// End-of-stream sentinel.  Mirrors `IOUtils.EOF` (-1) from Apache Commons IO.
///
/// Java's `Reader.read()` returns `-1` on EOF; this constant is the Rust
/// equivalent used throughout the lexer and reader modules.
pub(crate) const EOF: i32 = -1;

/// Returns `true` if `ch` is the EOF sentinel.
///
/// Convenience predicate matching the Java idiom `ch == IOUtils.EOF`.
#[inline]
pub(crate) fn is_eof(ch: i32) -> bool {
    ch == EOF
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- EOF constant ---

    #[test]
    fn eof_equals_negative_one() {
        // Java: public static final int EOF = -1;
        assert_eq!(EOF, -1);
    }

    #[test]
    fn eof_is_i32() {
        // Ensure the type is i32 (same width as Java int, signed).
        let v: i32 = EOF;
        assert_eq!(v, -1);
    }

    // --- is_eof ---

    #[test]
    fn is_eof_true_for_eof_constant() {
        assert!(is_eof(EOF));
    }

    #[test]
    fn is_eof_true_for_literal_minus_one() {
        assert!(is_eof(-1));
    }

    #[test]
    fn is_eof_false_for_zero() {
        // NUL character — not EOF
        assert!(!is_eof(0));
    }

    #[test]
    fn is_eof_false_for_printable_ascii() {
        for ch in b'A'..=b'Z' {
            assert!(!is_eof(ch as i32), "expected not-EOF for '{}'", ch as char);
        }
    }

    #[test]
    fn is_eof_false_for_cr() {
        assert!(!is_eof('\r' as i32));
    }

    #[test]
    fn is_eof_false_for_lf() {
        assert!(!is_eof('\n' as i32));
    }

    #[test]
    fn is_eof_false_for_max_char() {
        // U+FFFF — highest BMP code point, valid char but not EOF
        assert!(!is_eof(0xFFFF));
    }

    #[test]
    fn is_eof_false_for_minus_two() {
        // Other negative values are NOT EOF
        assert!(!is_eof(-2));
    }

    // --- Contract: EOF is distinct from every valid char code point ---

    #[test]
    fn eof_not_a_valid_unicode_scalar() {
        // EOF (-1) cannot be cast to a valid u32 code point, confirming it is
        // a sentinel and cannot be confused with any character.
        assert!(char::from_u32(EOF as u32).is_none());
    }

    // --- Symmetry: is_eof and == EOF agree ---

    #[test]
    fn is_eof_agrees_with_direct_comparison() {
        let samples: &[i32] = &[-1, 0, 1, 'a' as i32, '\n' as i32, 0xFFFF, i32::MAX];
        for &v in samples {
            assert_eq!(is_eof(v), v == EOF, "disagreement at {v}");
        }
    }
}
