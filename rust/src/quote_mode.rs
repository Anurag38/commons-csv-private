/// Enumerates quoting behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteMode {
    /// Quotes all fields.
    All,
    /// Quotes all non-null fields.
    AllNonNull,
    /// Quotes fields that contain special characters such as a field delimiter, quote character,
    /// or any of the characters in the line separator string.
    Minimal,
    /// Quotes all non-numeric fields.
    NonNumeric,
    /// Never quotes fields. When the delimiter occurs in data, the printer prefixes it with the
    /// escape character. If the escape character is not set, format validation throws an exception.
    None,
}

#[cfg(test)]
mod tests {
    use super::QuoteMode;

    #[test]
    fn all_variants_exist() {
        let variants = [
            QuoteMode::All,
            QuoteMode::AllNonNull,
            QuoteMode::Minimal,
            QuoteMode::NonNumeric,
            QuoteMode::None,
        ];
        assert_eq!(variants.len(), 5);
    }

    #[test]
    fn derives_work() {
        let a = QuoteMode::Minimal;
        let b = a;
        assert_eq!(a, b);

        let cloned = QuoteMode::All.clone();
        assert_eq!(cloned, QuoteMode::All);

        let dbg = format!("{:?}", QuoteMode::None);
        assert_eq!(dbg, "None");
    }

    #[test]
    fn variants_are_distinct() {
        assert_ne!(QuoteMode::All, QuoteMode::AllNonNull);
        assert_ne!(QuoteMode::All, QuoteMode::Minimal);
        assert_ne!(QuoteMode::All, QuoteMode::NonNumeric);
        assert_ne!(QuoteMode::All, QuoteMode::None);
        assert_ne!(QuoteMode::Minimal, QuoteMode::None);
    }
}
