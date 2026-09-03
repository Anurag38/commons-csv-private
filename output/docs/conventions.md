# Java → Rust Porting Conventions (Apache Commons CSV)

This document is the authoritative guide for porting Apache Commons CSV from Java to Rust.
Both copies (`output/docs/conventions.md` and `.parallel-agents/conventions.md`) are identical.

---

## 1. Crate / Module Layout

Each Java class maps to a single Rust source file under `output/src/`:

| Java class                    | Rust module file       | Notes                                      |
|-------------------------------|------------------------|--------------------------------------------|
| `CSVFormat`                   | `format.rs`            | Immutable value-type; clone-and-modify     |
| `CSVParser`                   | `parser.rs`            | Owns `Lexer`                               |
| `CSVPrinter`                  | `printer.rs`           |                                            |
| `CSVRecord` / `CSVMutableRecord` | `record.rs`         | Both variants in one file                  |
| `Lexer`                       | `lexer.rs`             | Owns `ExtendedBufferedReader`              |
| `ExtendedBufferedReader`      | `reader.rs`            | Owns the underlying `Read` source          |
| `Token`                       | `token.rs`             |                                            |
| `Constants`                   | `constants.rs`         | All `pub const` items                      |
| `QuoteMode`                   | `quote_mode.rs`        | Enum                                       |
| `Assertions`                  | *(inline)*             | Validation helpers inlined at call sites   |

The top-level `lib.rs` re-exports public items; `mod.rs` is not used at intermediate levels.
Do **not** modify `lib.rs` unless your task owns the scaffold.

---

## 2. Naming Conventions

### Getters
Java `getX()` → Rust `x()` (no `get_` prefix).

Examples:
- `getDelimiter()` → `delimiter()`
- `getQuoteCharacter()` → `quote_character()`
- `getRecordSeparator()` → `record_separator()`

### Builder / Wither methods
Java `withX(v)` → Rust `with_x(v)` returning **owned `Self`**.

`CSVFormat` is an **immutable value-type**: every `with_*` method clones `self`, modifies the
clone, and returns it. Callers chain: `format.with_delimiter(b',').with_quote(b'"')`.

### Enum variants
`QuoteMode` Java enum values map directly (SCREAMING_SNAKE → PascalCase per Rust convention):

| Java                   | Rust              |
|------------------------|-------------------|
| `QuoteMode.ALL`        | `QuoteMode::All`  |
| `QuoteMode.ALL_NON_NULL` | `QuoteMode::AllNonNull` |
| `QuoteMode.MINIMAL`    | `QuoteMode::Minimal` |
| `QuoteMode.NON_NUMERIC`| `QuoteMode::NonNumeric` |
| `QuoteMode.NONE`       | `QuoteMode::None` |

---

## 3. Error Handling Policy

Java throws three exception types. Rust maps each to a variant of `CsvError`:

```rust
#[derive(Debug)]
pub enum CsvError {
    Io(std::io::Error),
    IllegalArgument(String),
    IllegalState(String),
}
impl From<std::io::Error> for CsvError {
    fn from(e: std::io::Error) -> Self { CsvError::Io(e) }
}
```

| Java exception              | Rust variant                    | Differential oracle token     |
|-----------------------------|---------------------------------|-------------------------------|
| `IOException`               | `CsvError::Io(_)`               | `IOException`                 |
| `IllegalArgumentException`  | `CsvError::IllegalArgument(_)`  | `IllegalArgumentException`    |
| `IllegalStateException`     | `CsvError::IllegalStateException(_)` | `IllegalStateException`  |

**Differential oracle requirement**: when a parse/print case fails, the `csv-dump` binary must
output `{"error": "<ExceptionSimpleName>"}` using the Java simple-name token above
(e.g. `"IOException"`, not `"Io"`). Map `CsvError` variants to their token in the dumper's
error-serialization path.

All public APIs return `Result<T, CsvError>`. Internal helpers may use `CsvError` directly or
propagate with `?`.

---

## 4. Character / Sentinel Handling

### Sentinel values (replicate Java exactly)

Java uses `int` for lookahead and defines:

```java
// Constants.java
static final int END_OF_STREAM = -1;   // EOF
static final int UNDEFINED     = -2;   // uninitialized lookahead
```

Rust equivalent — use **`i32`** for any variable that may hold a sentinel:

```rust
pub const END_OF_STREAM: i32 = -1;
pub const UNDEFINED:     i32 = -2;
```

Never use `Option<char>` or `u32` for the lookahead/`lastChar` sentinel space; the arithmetic
and comparison patterns from Java must translate 1-for-1 to `i32`.

### DISABLED sentinel for optional characters

`Lexer.java` uses `'￾'` as a disabled-flag for optional single-character settings
(quote, escape, commentMarker):

```java
private static final char DISABLED = '￾';
// ...
return c == null ? DISABLED : c.charValue();
```

Rust equivalent — store optional chars as `i32` in Lexer-internal state:

```rust
pub const DISABLED: i32 = 0xFFFE;  // ￾ — char is not set / disabled
```

When a `CSVFormat` field (e.g. `quoteChar`) is `None`, the Lexer's cached copy must be
`DISABLED` (`0xFFFE`), **not** `0`, `'\0'`, or any other sentinel.

### `char` vs `i32` usage rules

- **Content characters** (record data, delimiter, record separator characters) → `char` (or
  `u8` for single-byte ASCII-range values when appropriate).
- **Lookahead / `lastChar` / EOF checks** → `i32` (holds `-1`, `-2`, or a valid Unicode scalar
  cast to `i32`).
- Cast a lookahead `i32` to `char` only after confirming `>= 0` and it is a valid scalar.

---

## 5. `Character.isWhitespace` — Critical Divergence

Java's `Character.isWhitespace(int)` and Rust's `char::is_whitespace()` are **NOT equivalent**.

### Java `Character.isWhitespace` returns `true` for:
- `'\t'` (U+0009 HORIZONTAL TAB)
- `'\n'` (U+000A LINE FEED)
- `'\x0B'` (U+000B VERTICAL TABULATION)
- `'\f'` (U+000C FORM FEED)
- `'\r'` (U+000D CARRIAGE RETURN)
- `'\x1C'` (U+001C FILE SEPARATOR)
- `'\x1D'` (U+001D GROUP SEPARATOR)
- `'\x1E'` (U+001E RECORD SEPARATOR)
- `'\x1F'` (U+001F UNIT SEPARATOR)
- `' '`  (U+0020 SPACE)

### Rust `char::is_whitespace()` additionally returns `true` for:
- All Unicode `Zs` category characters (e.g. U+00A0 NO-BREAK SPACE, U+2003 EM SPACE, …)
- Several other Unicode whitespace code points not in Java's list

### Rule: **always use a hand-written `is_java_whitespace(c: i32) -> bool`**

```rust
/// Replicates Java Character.isWhitespace(int) exactly.
/// Used for ignoreSurroundingSpaces and trim logic.
pub fn is_java_whitespace(c: i32) -> bool {
    matches!(c, 0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0x1C | 0x1D | 0x1E | 0x1F | 0x20)
}
```

Every site that trims surrounding spaces (`ignoreSurroundingSpaces`) or checks `trim` MUST call
`is_java_whitespace`, never `char::is_whitespace`.

---

## 6. Ownership Map

```
CSVParser
  └─ owns Lexer
       └─ owns ExtendedBufferedReader
            └─ owns Box<dyn Read>  (the underlying reader)
```

- `CSVParser` is constructed with a `Box<dyn Read>` (or a concrete reader type).
- `Lexer` is constructed by `CSVParser`; `ExtendedBufferedReader` is constructed by `Lexer`.
- No shared mutable ownership in this chain; use straight Rust ownership transfer.

### Header map sharing across records

`CSVParser` maintains the column-name → index map once (after reading / configuring the header).
Each `CSVRecord` gets an `Arc<HashMap<String, usize>>` clone (cheap pointer copy):

```rust
pub struct CSVParser<R: Read> {
    header_map: Arc<HashMap<String, usize>>,
    // ...
}
pub struct CSVRecord {
    values: Vec<String>,
    header_map: Arc<HashMap<String, usize>>,
    // ...
}
```

Use `Arc` (not `Rc`) to keep records `Send`. The map is written once and never mutated after
construction; no `RwLock` is needed.

---

## 7. Encoding

**UTF-8 only.** The Rust port does not support other encodings.

- `ExtendedBufferedReader` reads bytes and decodes as UTF-8. Invalid sequences are a hard error
  (`CsvError::Io`).
- All `String` / `&str` in the API are valid UTF-8.

---

## 8. Java → Rust Hazards (from C→Rust catalog, adapted)

### Integer / char widening
Java silently widens `char` to `int` in arithmetic. In Rust, cast explicitly:
`c as i32` when storing into a sentinel-holding `i32`.

### `Character.isWhitespace` divergence
As described in §5. Never use `char::is_whitespace()` in ported logic.

### `StringBuilder` → `String` buffering
Java appends to `StringBuilder` then calls `.toString()`. Rust equivalent: push to a `String`
with `.push_str()` / `.push()`, or collect into a `String`.

### `BufferedReader` lookahead / `mark` semantics
`ExtendedBufferedReader` uses a 1-character lookahead (stored in `lastChar: i32`) and a
`mark`/`reset` emulation. Rust's `BufReader` has no `mark`/`reset`. Implement the 1-char
lookahead manually: `last_char: i32` field initialized to `UNDEFINED`, updated on each `read()`
call. Do **not** rely on `BufReader::seek` or any `Seek` bound unless the Java code explicitly
used random-access.

### `null` vs `Option`
Java nullable `Character` fields in `CSVFormat` (quote, escape, commentMarker) map to
`Option<char>`. When passed into Lexer, convert `None` → `DISABLED` sentinel as described in §4.
