# Java → Rust port conventions (Apache Commons CSV)

Single source of truth: `/ramdisk/1/source/src/main/java/org/apache/commons/csv/*.java`.
Target crate: `/ramdisk/1/output/` (crate name `commons_csv`).

## Module / file layout (crate `commons_csv`, one crate, module per Java type)
| Rust file                | Java source                          | Public type(s) |
|--------------------------|--------------------------------------|----------------|
| `src/constants.rs`       | Constants.java                       | internal consts |
| `src/quote_mode.rs`      | QuoteMode.java                       | `QuoteMode` enum |
| `src/duplicate_header_mode.rs` | DuplicateHeaderMode.java        | `DuplicateHeaderMode` enum |
| `src/error.rs`           | CSVException.java                    | `CsvError` (a.k.a. CSVException) |
| `src/token.rs`           | Token.java                           | internal `Token`, `TokenType` |
| `src/reader.rs`          | ExtendedBufferedReader.java          | internal `ExtendedBufferedReader` |
| `src/lexer.rs`           | Lexer.java                           | internal `Lexer` |
| `src/format.rs`          | CSVFormat.java (config/builder/predefined/validate) | `CSVFormat`, `CsvFormatBuilder`, `Predefined` |
| `src/format_print.rs`    | CSVFormat.java (print/quote/escape, ~L2206-2605) | `impl CSVFormat` print methods |
| `src/record.rs`          | CSVRecord.java                       | `CSVRecord` |
| `src/parser.rs`          | CSVParser.java                       | `CSVParser`, `CsvParserBuilder` |
| `src/printer.rs`         | CSVPrinter.java                      | `CSVPrinter` |
| `src/bin/csv-oracle.rs`  | (oracle harness)                     | CLI implementing `/ramdisk/1/output/CANDIDATE_PROTOCOL.md` |

## Naming / symbol map
- Java `CSVFormat.Builder` → `CsvFormatBuilder` (returned by `CSVFormat::builder()`).
- Java `CSVParser.Builder` → `CsvParserBuilder`.
- Java `getXxx()` getters → Rust `xxx()` methods (drop `get`), preserving return semantics
  (e.g. `Character` → `Option<char>`, `String[]` → `Option<Vec<String>>`/`&[String]`).
- Preserve the null-vs-empty distinction: a CSV field can be `None` (null) vs `Some("")`.
  Represent record field values as `Option<String>` internally where the reference distinguishes
  null (see `handleNull` / nullString / strict-quote-mode semantics).
- `Character` config (quote/escape/commentMarker) → `Option<char>`; a `None` means "disabled".

## Error handling
- One error enum `CsvError` (the CSVException analogue). Parsing/printing return `Result<_, CsvError>`.
- Preserve WHICH conditions error and their classification (the oracle compares by an error class
  name, not message text): e.g. invalid parse sequence, EOF before encapsulated token finished
  (non-lenient), invalid char between encapsulated token and delimiter (no trailingData), EOF while
  processing escape, missing header name (allowMissingColumnNames false), duplicate header
  (DISALLOW / ALLOW_EMPTY violated), quote==delimiter etc. from `validate()`.
- Config-time validation errors (Java IllegalArgumentException from `validate()`) map to a
  distinct `CsvError` variant / classification.

## unsafe / ownership
- No `unsafe`. Idiomatic borrowing. The lexer holds a `&CSVFormat` (or owns a copy) + the reader.
- `CSVFormat` is cheap-cloneable (Java `copy()` is used by parser/printer) — derive `Clone`.

## Build profile (perf — pin like-for-like)
- `Cargo.toml` `[profile.release]`: `opt-level = 3`, `lto = true`, `codegen-units = 1`, `panic = "abort"` is OPTIONAL (avoid if it complicates the bin). The perf candidate is ALWAYS the release build.
- The `csv-oracle` bin's `perf` subcommand measures IN-PROCESS amortized (N iterations, discard first, median) — never per-record process spawn.

## Behavioral fidelity checklist (C-like → Rust divergence for THIS port)
- Char handling: Java `char` is UTF-16 code unit; input here is decoded text. Operate on Rust
  `char`s (Unicode scalar values). The reference's whitespace test is `Character.isWhitespace`;
  its trim test is `ch <= ' '`. Match `ch <= ' '` for trim and `char::is_whitespace()` semantics
  where the reference uses `Character.isWhitespace` — verify against fixtures; if they diverge on a
  specific char, the fixture is the arbiter.
- Line counting: CRLF counts as ONE line; lone CR or LF counts one; unterminated final line counts.
- `readEndOfLine` silently consumes the LF of a CRLF (mutates position/line/lastChar).
- `isDelimiter`/`isEscapeDelimiter` CONSUME input for multi-char delimiters — call exactly once per
  position (mirror the Lexer's `delimiter` boolean guard).
- Doubled quote inside a quoted field → single literal quote. Escape mapping: r→CR, n→LF, t→TAB,
  b→BACKSPACE(), f→FF(); a literal CR/LF/FF/TAB/BACKSPACE after escape returns itself;
  EOF after escape → error.
- Quoting decision in MINIMAL mode is subtle (empty leading field, first char ≤ '#', whitespace,
  comment marker, embedded delimiter/quote/escape/CR/LF, trailing whitespace, multi-char delimiter
  straddle) — port `printWithQuotes` faithfully; fixtures pin it.

## Verification
- Truth = the differential oracle in `.parallel-agents/oracle/` + fixtures in
  `.parallel-agents/tests/fixtures/` (expected values captured from the Java reference).
- Every worker must implement/keep the `csv-oracle` bin working and run
  `bash /ramdisk/1/.parallel-agents/tests/test.sh` to check parity against the reference.
- Protocol the `csv-oracle` bin MUST implement: `/ramdisk/1/output/CANDIDATE_PROTOCOL.md`.
