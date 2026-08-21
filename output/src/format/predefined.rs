use crate::constants;
use crate::duplicate_header_mode::DuplicateHeaderMode;
use crate::format::{CsvFormat, CsvFormatBuilder};
use crate::quote_mode::QuoteMode;
use std::sync::OnceLock;

// ---- Predefined format accessors ----

fn default_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::new_default()
            .build()
            .expect("DEFAULT format always valid")
    })
}

fn excel_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::from_format(default_fmt())
            .set_ignore_empty_lines(false)
            .set_allow_missing_column_names(true)
            .set_trailing_data(true)
            .set_lenient_eof(true)
            .build()
            .expect("EXCEL format always valid")
    })
}

fn informix_unload_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::from_format(default_fmt())
            .set_delimiter_char(constants::PIPE)
            .set_escape_char(constants::BACKSLASH)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .build()
            .expect("INFORMIX_UNLOAD format always valid")
    })
}

fn informix_unload_csv_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::from_format(default_fmt())
            .set_delimiter_char(constants::COMMA.chars().next().unwrap())
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .build()
            .expect("INFORMIX_UNLOAD_CSV format always valid")
    })
}

fn mongodb_csv_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::from_format(default_fmt())
            .set_delimiter_char(constants::COMMA.chars().next().unwrap())
            .set_escape_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_mode_val(QuoteMode::MINIMAL)
            .build()
            .expect("MONGODB_CSV format always valid")
    })
}

fn mongodb_tsv_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::from_format(default_fmt())
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_quote_mode_val(QuoteMode::MINIMAL)
            .set_skip_header_record(false)
            .build()
            .expect("MONGODB_TSV format always valid")
    })
}

fn mysql_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::from_format(default_fmt())
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .set_record_separator_char(constants::LF)
            .set_null_string_str(constants::SQL_NULL_STRING)
            .set_quote_mode_val(QuoteMode::ALL_NON_NULL)
            .build()
            .expect("MYSQL format always valid")
    })
}

fn oracle_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        // On Linux, System.lineSeparator() is "\n"
        CsvFormatBuilder::from_format(default_fmt())
            .set_delimiter_char(constants::COMMA.chars().next().unwrap())
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_null_string_str(constants::SQL_NULL_STRING)
            .set_trim(true)
            .set_record_separator_str("\n")
            .set_quote_mode_val(QuoteMode::MINIMAL)
            .build()
            .expect("ORACLE format always valid")
    })
}

fn postgresql_csv_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::from_format(default_fmt())
            .set_delimiter_char(constants::COMMA.chars().next().unwrap())
            .set_escape(None)
            .set_ignore_empty_lines(false)
            .set_quote_char(constants::DOUBLE_QUOTE_CHAR)
            .set_record_separator_char(constants::LF)
            .set_null_string_str(constants::EMPTY)
            .set_quote_mode_val(QuoteMode::ALL_NON_NULL)
            .build()
            .expect("POSTGRESQL_CSV format always valid")
    })
}

fn postgresql_text_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::from_format(default_fmt())
            .set_delimiter_char(constants::TAB)
            .set_escape_char(constants::BACKSLASH)
            .set_ignore_empty_lines(false)
            .set_quote(None)
            .set_record_separator_char(constants::LF)
            .set_null_string_str(constants::SQL_NULL_STRING)
            .set_quote_mode_val(QuoteMode::ALL_NON_NULL)
            .build()
            .expect("POSTGRESQL_TEXT format always valid")
    })
}

fn rfc4180_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::from_format(default_fmt())
            .set_ignore_empty_lines(false)
            .build()
            .expect("RFC4180 format always valid")
    })
}

fn tdf_fmt() -> &'static CsvFormat {
    static CELL: OnceLock<CsvFormat> = OnceLock::new();
    CELL.get_or_init(|| {
        CsvFormatBuilder::from_format(default_fmt())
            .set_delimiter_char(constants::TAB)
            .set_ignore_surrounding_spaces(true)
            .build()
            .expect("TDF format always valid")
    })
}

/// Get a predefined format by name (matches Java CSVFormat.valueOf / Predefined enum).
pub fn value_of(name: &str) -> Option<CsvFormat> {
    match name {
        "DEFAULT" | "Default" => Some(default_fmt().clone()),
        "EXCEL" | "Excel" => Some(excel_fmt().clone()),
        "INFORMIX_UNLOAD" | "InformixUnload" => Some(informix_unload_fmt().clone()),
        "INFORMIX_UNLOAD_CSV" | "InformixUnloadCsv" => Some(informix_unload_csv_fmt().clone()),
        "MONGODB_CSV" | "MongoDBCsv" => Some(mongodb_csv_fmt().clone()),
        "MONGODB_TSV" | "MongoDBTsv" => Some(mongodb_tsv_fmt().clone()),
        "MYSQL" | "MySQL" => Some(mysql_fmt().clone()),
        "ORACLE" | "Oracle" => Some(oracle_fmt().clone()),
        "POSTGRESQL_CSV" | "PostgreSQLCsv" => Some(postgresql_csv_fmt().clone()),
        "POSTGRESQL_TEXT" | "PostgreSQLText" => Some(postgresql_text_fmt().clone()),
        "RFC4180" => Some(rfc4180_fmt().clone()),
        "TDF" => Some(tdf_fmt().clone()),
        _ => None,
    }
}

// ---- Public static-like getters ----

pub fn csv_format_default() -> CsvFormat {
    default_fmt().clone()
}
pub fn csv_format_excel() -> CsvFormat {
    excel_fmt().clone()
}
pub fn csv_format_informix_unload() -> CsvFormat {
    informix_unload_fmt().clone()
}
pub fn csv_format_informix_unload_csv() -> CsvFormat {
    informix_unload_csv_fmt().clone()
}
pub fn csv_format_mongodb_csv() -> CsvFormat {
    mongodb_csv_fmt().clone()
}
pub fn csv_format_mongodb_tsv() -> CsvFormat {
    mongodb_tsv_fmt().clone()
}
pub fn csv_format_mysql() -> CsvFormat {
    mysql_fmt().clone()
}
pub fn csv_format_oracle() -> CsvFormat {
    oracle_fmt().clone()
}
pub fn csv_format_postgresql_csv() -> CsvFormat {
    postgresql_csv_fmt().clone()
}
pub fn csv_format_postgresql_text() -> CsvFormat {
    postgresql_text_fmt().clone()
}
pub fn csv_format_rfc4180() -> CsvFormat {
    rfc4180_fmt().clone()
}
pub fn csv_format_tdf() -> CsvFormat {
    tdf_fmt().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_format() {
        let fmt = csv_format_default();
        assert_eq!(fmt.delimiter(), ',');
        assert_eq!(fmt.quote_character(), Some('"'));
        assert_eq!(fmt.record_separator(), Some("\r\n"));
        assert!(fmt.ignore_empty_lines());
        assert_eq!(fmt.duplicate_header_mode(), Some(DuplicateHeaderMode::ALLOW_ALL));
        assert!(fmt.escape_character().is_none());
        assert!(fmt.null_string().is_none());
    }

    #[test]
    fn test_rfc4180_format() {
        let fmt = csv_format_rfc4180();
        assert_eq!(fmt.delimiter(), ',');
        assert_eq!(fmt.quote_character(), Some('"'));
        assert_eq!(fmt.record_separator(), Some("\r\n"));
        assert!(!fmt.ignore_empty_lines());
    }

    #[test]
    fn test_excel_format() {
        let fmt = csv_format_excel();
        assert_eq!(fmt.delimiter(), ',');
        assert!(!fmt.ignore_empty_lines());
        assert!(fmt.allow_missing_column_names());
        assert!(fmt.trailing_data());
        assert!(fmt.lenient_eof());
    }

    #[test]
    fn test_mysql_format() {
        let fmt = csv_format_mysql();
        assert_eq!(fmt.delimiter(), '\t');
        assert_eq!(fmt.escape_character(), Some('\\'));
        assert!(!fmt.ignore_empty_lines());
        assert!(fmt.quote_character().is_none());
        assert_eq!(fmt.record_separator(), Some("\n"));
        assert_eq!(fmt.null_string(), Some("\\N"));
        assert_eq!(fmt.quote_mode(), Some(QuoteMode::ALL_NON_NULL));
    }

    #[test]
    fn test_informix_unload_format() {
        let fmt = csv_format_informix_unload();
        assert_eq!(fmt.delimiter(), '|');
        assert_eq!(fmt.escape_character(), Some('\\'));
        assert_eq!(fmt.quote_character(), Some('"'));
        assert_eq!(fmt.record_separator(), Some("\n"));
    }

    #[test]
    fn test_oracle_format() {
        let fmt = csv_format_oracle();
        assert_eq!(fmt.delimiter(), ',');
        assert_eq!(fmt.escape_character(), Some('\\'));
        assert!(!fmt.ignore_empty_lines());
        assert_eq!(fmt.quote_character(), Some('"'));
        assert_eq!(fmt.null_string(), Some("\\N"));
        assert!(fmt.trim());
        assert_eq!(fmt.record_separator(), Some("\n"));
        assert_eq!(fmt.quote_mode(), Some(QuoteMode::MINIMAL));
    }

    #[test]
    fn test_postgresql_csv_format() {
        let fmt = csv_format_postgresql_csv();
        assert_eq!(fmt.delimiter(), ',');
        assert!(fmt.escape_character().is_none());
        assert!(!fmt.ignore_empty_lines());
        assert_eq!(fmt.quote_character(), Some('"'));
        assert_eq!(fmt.record_separator(), Some("\n"));
        assert_eq!(fmt.null_string(), Some(""));
        assert_eq!(fmt.quote_mode(), Some(QuoteMode::ALL_NON_NULL));
    }

    #[test]
    fn test_postgresql_text_format() {
        let fmt = csv_format_postgresql_text();
        assert_eq!(fmt.delimiter(), '\t');
        assert_eq!(fmt.escape_character(), Some('\\'));
        assert!(fmt.quote_character().is_none());
        assert_eq!(fmt.record_separator(), Some("\n"));
        assert_eq!(fmt.null_string(), Some("\\N"));
        assert_eq!(fmt.quote_mode(), Some(QuoteMode::ALL_NON_NULL));
    }

    #[test]
    fn test_tdf_format() {
        let fmt = csv_format_tdf();
        assert_eq!(fmt.delimiter(), '\t');
        assert!(fmt.ignore_surrounding_spaces());
        assert!(fmt.ignore_empty_lines());
    }

    #[test]
    fn test_mongodb_csv_format() {
        let fmt = csv_format_mongodb_csv();
        assert_eq!(fmt.delimiter(), ',');
        assert_eq!(fmt.escape_character(), Some('"'));
        assert_eq!(fmt.quote_character(), Some('"'));
        assert_eq!(fmt.quote_mode(), Some(QuoteMode::MINIMAL));
    }

    #[test]
    fn test_mongodb_tsv_format() {
        let fmt = csv_format_mongodb_tsv();
        assert_eq!(fmt.delimiter(), '\t');
        assert_eq!(fmt.escape_character(), Some('"'));
        assert_eq!(fmt.quote_character(), Some('"'));
        assert_eq!(fmt.quote_mode(), Some(QuoteMode::MINIMAL));
        assert!(!fmt.skip_header_record());
    }

    #[test]
    fn test_value_of() {
        let fmt = value_of("DEFAULT").unwrap();
        assert_eq!(fmt.delimiter(), ',');
        let fmt2 = value_of("MYSQL").unwrap();
        assert_eq!(fmt2.delimiter(), '\t');
        assert!(value_of("UNKNOWN").is_none());
    }
}
