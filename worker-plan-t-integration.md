# Task: Wire CSVFormat parse/print convenience + cross-type round-trip tests
## Steps
- [x] Read reference implementation (csv_format.rs, csv_parser.rs, csv_printer.rs)
- [x] Check existing tests and naming patterns
- [x] Verify parse/print methods already exist in csv_format.rs (lines 512-521)
- [ ] Run cargo test to confirm all tests pass
- [ ] Commit & submit for merge

## Findings
- `CsvFormat::parse` and `CsvFormat::print` already implemented at lines 512-521
- All required test naming patterns already present:
  - `test_predefined_formats_*` → covers "predefined"
  - `test_quoting_modes_*` / `test_quoting_escape_*` → covers "quot"
  - `test_header_handling_*` → covers "header"
  - `test_roundtrip_*` → covers "roundtrip"
- Tests cover MySQL/PostgreSQL escape mode, quoting modes, header handling, round-trips

## Files
- rust/src/csv_format.rs (already complete, verify tests pass)
