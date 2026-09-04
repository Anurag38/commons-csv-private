# Java → Rust Conventions for commons-csv Port

## Module Layout

| Java class | Rust module | Notes |
|---|---|---|
| `Constants` | `constants` | Public constants (not just package-private) |
| `QuoteMode` | `quote_mode` | `QuoteMode` enum |
| `Token` / `Token.Type` | `token` | `Token` struct + `TokenType` enum |
| `ExtendedBufferedReader` | `extended_buffered_reader` | `ExtendedBufferedReader<R: BufRead>` |
| `Lexer` | `lexer` | `Lexer<R: BufRead>` |
| `CSVFormat` | `format` | `CSVFormat` struct |
| `CSVRecord` / `CSVMutableRecord` | `record` | `CSVRecord` (mutable via `&mut self` methods) |
| `CSVParser` | `parser` | `CSVParser<R: BufRead>` — also impl `Iterator` |
| `CSVPrinter` | `printer` | `CSVPrinter<W: Write>` |

## Java Symbol → Rust Symbol Map

| Java | Rust |
|---|---|
| `CSVFormat.DEFAULT` | `CSVFormat::default_format()` |
| `CSVFormat.EXCEL` | `CSVFormat::excel()` |
| `CSVFormat.RFC4180` | `CSVFormat::rfc4180()` |
| `CSVFormat.MYSQL` | `CSVFormat::mysql()` |
| `CSVFormat.withXxx(v)` | `format.with_xxx(v)` (consuming wither, returns `Self` or `Result<Self>`) |
| `CSVRecord.get(int)` | `record.get(usize)` |
| `CSVRecord.get(String)` | `record.get_by_name(&str)` |
| `Token.Type` | `TokenType` enum |
| `token.type` | `token.token_type` |
| `token.isReady` | `token.is_ready` |
| `Constants.END_OF_STREAM` | `constants::END_OF_STREAM` (i32 = -1) |
| `Constants.UNDEFINED` | `constants::UNDEFINED` (i32 = -2) |
| `Constants.RS` (30) | `constants::RS` (char `\x1E`) |
| `Constants.US` (31) | `constants::US` (char `\x1F`) |

## Error Handling Policy

Java uses two categories of failure that map to Rust as follows:

| Java | Rust |
|---|---|
| `IOException` from reader/writer | `CsvError::Io(io::Error)` — propagate via `?` |
| Parse errors (encapsulation, EOF) | `CsvError::InvalidCharAfterEncapsulatedToken`, `EofBeforeClosingQuote`, `EofInEscapeSequence` |
| `IllegalArgumentException` in `CSVFormat.validate()` | `CsvError::InvalidFormat(String)` — returned from withers/validation, NOT panic |
| Assertion errors in Assertions.java | `panic!` (programmer errors, not user data errors) |

Use `Result<T>` throughout. Panic only for invariants that can only be broken by bugs in the port itself (equivalent to Java `AssertionError`).

## Null Handling

Java uses nullable `String` fields throughout the API. Rust equivalent:

- Java `String` field (never null in practice) → Rust `String`
- Java `String` field (can be null) → Rust `Option<String>`
- Java `Character` field (can be null, e.g. `quoteCharacter`) → Rust `Option<char>`
- The `nullString` setting: when set, a field equal to `nullString` is returned as `None` from `CSVRecord::get_by_name` / `get`. The parser stores such fields as `None` in `CSVRecord::values`.

## char / UTF-16 vs UTF-8 Note

Java `char` is a **UTF-16 code unit** (16-bit). The CSV lexer operates character-by-character using these code units. Rust `char` is a **Unicode scalar value** (U+0000–U+D7FF, U+E000–U+10FFFF), i.e. a 32-bit type that maps directly to a Unicode code point.

Key implications for the port:
- For the BMP (U+0000–U+FFFF), Java `char` == Rust `char` in value (modulo surrogate pairs U+D800–U+DFFF, which are invalid in Rust `char` and cannot appear in valid UTF-8 input anyway).
- **Character position counting**: Java's `ExtendedBufferedReader.getPosition()` counts UTF-16 code units. Rust's `ExtendedBufferedReader::position()` counts Unicode scalar values (`char`). For BMP-only CSV data these agree; for supplementary characters (rare in CSV) they diverge. Document this in any position-sensitive code.
- **`i32` sentinels**: `END_OF_STREAM = -1` and `UNDEFINED = -2` are returned as `i32` (not `char`) by `read()` and `peek()`, matching Java's `int` return from `Reader.read()`.
- All constants in `constants.rs` fit within ASCII, so `char` vs `u16` makes no difference for them.
