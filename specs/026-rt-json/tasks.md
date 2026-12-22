# Tasks: 026 `rt:json`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/json/tests/errors/` error corpus and JSONTestSuite runner; fail first (FR-003, SC-001)
- [ ] T002 [US2] round-trip tests against `JSON.stringify` output (FR-005)

## Phase 2: the module
- [ ] T003 [US1] `std/json/` and `crates/rtc-lower/src/json_codegen.rs`: `json.parse`, `json.tryParse`, `json.stringify`, `json.stringifyBytes`, `json.parseLines`, `json.stringifyLines`, `json.codec`, `Codec.prototype.parse`, `Codec.prototype.tryParse`, `Codec.prototype.stringify`, `JsonValue`, `JsonObject`, `json.value`, `json.pointer` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006, FR-007)
- [ ] T004 [US1] `std/json/` and `crates/rtc-lower/src/json_codegen.rs`: `json.equals`, `json.merge` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006, FR-007)
- [x] T005 `crates/rt-std-json/`: SIMD structural scanning with run-time dispatch in `src/scan.rs` and `src/arch/`, and the reader and the writer that the generated codecs call (FR-004, FR-005, FR-008)
- [ ] T006 `std/json/tests/`: exact numeric decoding tests for each numeric type (FR-004)
- [ ] T007 `std/json/tests/codec_options.test.ts` and `lines.test.ts` (backpressure with a slow consumer) first; then codec options at compile time and the NDJSON streams (FR-006, FR-007)

## Fuzzing (D-054)

- [ ] T008 `fuzz/targets/json_reader.rs`: the reader and the writer; `fuzz/targets/json_typed.rs`: typed decoding against generated decoders, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)
## Phase 3: closing
- [ ] T009 `docs/tracking.md`: throughput benchmarks (SC-002, SC-003)
- [ ] T010 coverage of `std/json/` and `rt-std-json` at 95 % (SC-001)

