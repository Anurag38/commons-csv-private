# Differential CLI protocol (Java reference driver ⇄ Rust candidate)

Both the Java reference driver (`OracleDriver`) and the Rust candidate binary
(`output/src/bin/csv_cli.rs`) implement the SAME stdin→stdout JSON protocol, so the
oracle can run identical cases against both and diff the results.

## Invocation
- Read ALL of stdin (one JSON value). Write ONE JSON value to stdout. Exit code 0 even on
  per-case errors (errors are captured IN the response, not via exit code).
- stdin is a **batch**: `{"cases": [ <Request>, ... ]}` → stdout `{"results": [ <Response>, ... ]}`
  (results in the same order). Running a whole battery in one process amortizes startup so
  perf timing measures work, not process spawn.

## Request
```json
{
  "op": "parse" | "print" | "describe",
  "format": <FormatSpec>,
  "input": "<csv text>",                 // op=parse
  "records": [ [ "v", null, "v2" ], ... ] // op=print  (null = a null value)
}
```

### FormatSpec (start from `base`, then apply any present overrides)
```json
{
  "base": "DEFAULT",   // DEFAULT|EXCEL|RFC4180|TDF|MYSQL|ORACLE|POSTGRESQL_CSV|
                       //   POSTGRESQL_TEXT|INFORMIX_UNLOAD|INFORMIX_UNLOAD_CSV|MONGODB_CSV|MONGODB_TSV
  "delimiter": ",",                 // string (>=1 char)
  "quote": "\"",                    // 1-char string, or null to disable
  "quoteMode": "MINIMAL",           // ALL|ALL_NON_NULL|MINIMAL|NON_NUMERIC|NONE, or null
  "escape": "\\",                   // 1-char string, or null
  "commentMarker": "#",             // 1-char string, or null
  "nullString": "\\N",              // string, or null
  "recordSeparator": "\r\n",        // string, or null
  "header": ["a","b"],              // null = no header; [] = first record is header; [..] = explicit
  "skipHeaderRecord": false,
  "ignoreEmptyLines": true,
  "ignoreSurroundingSpaces": false,
  "trim": false,
  "trailingDelimiter": false,
  "allowMissingColumnNames": false,
  "ignoreHeaderCase": false,
  "duplicateHeaderMode": "ALLOW_ALL", // ALLOW_ALL|ALLOW_EMPTY|DISALLOW
  "lenientEof": false,
  "trailingData": false,
  "maxRows": 0
}
```
A field ABSENT from the spec keeps the `base` value. A field present as JSON `null` means the
Java nullable is set to null / disabled (for quote/escape/commentMarker/nullString/quoteMode/
recordSeparator/header). Booleans/strings present override.

## Responses
`op=parse`:
```json
{
  "records": [
    {"values": ["a", null, "c"], "recordNumber": 1, "comment": null}
  ],
  "headerNames": ["a","b"],          // or null if no header
  "headerMap": {"a": 0, "b": 1},     // name->index, or null
  "firstEndOfLine": "\r\n",          // or null
  "error": null
}
```
`op=print`:
```json
{ "output": "a,b\r\n", "error": null }
```
`op=describe` — dump the resolved format's getters:
```json
{
  "delimiterString": ",", "quote": "\"", "quoteMode": null, "escape": null,
  "commentMarker": null, "nullString": null, "recordSeparator": "\r\n",
  "ignoreEmptyLines": true, "ignoreSurroundingSpaces": false, "trim": false,
  "trailingDelimiter": false, "skipHeaderRecord": false, "allowMissingColumnNames": false,
  "ignoreHeaderCase": false, "duplicateHeaderMode": "ALLOW_ALL", "lenientEof": false,
  "trailingData": false, "maxRows": 0, "header": null,
  "error": null
}
```

## Errors
On any per-case exception, the response is `{"...": null-ish, "error": {"kind": "<k>", "type": "<name>"}}`
where `kind` ∈ {`csv`, `illegal_argument`, `illegal_state`, `io`}. The oracle compares
`error == null?` and, when non-null, the normalized `kind` (NOT the free-text message).

Mapping:
- Java `CSVException`, `IOException` subclasses from lexer → `kind: "csv"` (parse errors) /
  `io` (I/O). Use `csv` for malformed-CSV parse errors.
- Java `IllegalArgumentException` (bad config, missing/duplicate header) → `illegal_argument`.
- Java `IllegalStateException` → `illegal_state`.
- Rust maps `CsvError::{Csv,IllegalArgument,IllegalState,Io}` → the same kinds.

## Char escaping in JSON
All strings are UTF-8 JSON strings with standard JSON escaping. Control chars (CR/LF/TAB) are
carried literally via JSON `\r`,`\n`,`\t`. No BOM.
