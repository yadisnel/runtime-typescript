# Tasks: 006 Parser and module graph

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: copied and imported code (D-046)

- [x] T001 `crates/rtc-swc`: import `swc_ecma_parser`, `swc_ecma_ast`, `swc_ecma_codegen` and the parts of `swc_common` they use from a pinned commit, their tests first, every third-party dependency replaced by a workspace crate, the output equal to the original's on SWC's fixtures; the visitors and the minifier come with 043 T005 (D-059) (FR-001, SC-001)

## Phase 2: story 1, parsing (P1)

- [x] T002 [US1] `crates/rtc-tests/syntax/`: 200 erroneous files with expected diagnostics, BOM and CRLF cases, invalid UTF-8; fail first (FR-003, FR-004, SC-001)
- [x] T003 [US1] `crates/rtc-syntax/src/parse.rs`: SWC in TypeScript mode, JSX for `.tsx`, standard decorators, error recovery up to 100 errors and the nesting limit of `syntax::too-deep`, on the caller's thread (FR-001, FR-003)
- [x] T004 [US1] `crates/rtc-syntax/src/codes.rs`: the code of every SWC error kind, through `SyntaxError::family`, an exhaustive `match` that does not compile with an unmapped kind, and the test that every code is one of `contracts/syntax-codes.md` (FR-003)
- [x] T005 [US1] `crates/rtc-syntax/src/source_map.rs`: byte offsets to UTF-16 line and column, BOM, CR and CRLF; property tests (FR-004)
- [x] T006 [P] [US1] `crates/rtc-syntax/src/{ext.rs, imports.rs, json.rs}`: extension checks, the imports of a module with their kind and attribute, and JSON modules with `with { type: "json" }` read by `rt-json-core` (FR-002)

## Phase 3: story 2, resolution (P1)

- [x] T007 [US2] `crates/rtc-tests/resolve/`: one project per row of `contracts/resolution.md` and per error code; fail first (FR-005, SC-001)
- [x] T008 [US2] `crates/rtc-resolve/src/rules.rs`: rules 1 to 7 in order (FR-005, FR-008)
- [x] T009 [US2] `crates/rtc-resolve/src/specifier.rs`: relative resolution with extensions, ambiguity, case mismatch, outside-project symlinks (FR-006)
- [x] T010 [US2] `module::not-declared` with npm alternatives from `data/npm-top.txt` and `data/npm-alternatives.toml`, with the test that every suggested module exists (FR-007)
- [x] T011 [P] [US2] `crates/rtc-resolve/src/specifier.rs`: asset specifiers as asset modules (FR-009)

## Phase 4: story 3, entry points and graph (P1)

- [ ] T012 [US3] `crates/rtc-resolve/tests/entries.rs`: entry kinds, route patterns of `contracts/routes.md`, duplicates, unreachable modules; fail first (FR-010, FR-011, FR-012)
- [ ] T013 [US3] `crates/rtc-resolve/src/entries.rs` and `routes.rs` (FR-010, FR-011)
- [ ] T014 [US3] `crates/rtc-resolve/src/graph.rs`: reachability, server-only marking, `module::server-in-client`, cycles in post-order, `module::tdz-certain` (FR-012, FR-013)
- [ ] T015 [US3] `crates/rtc-resolve/src/hash.rs`: content and interface hashes with tests that an implementation change does not change importers' hashes (FR-014)
- [ ] T016 [US3] `crates/rtc-resolve/src/graph.rs`: parallel parsing and resolution on host cores, on threads with the 256 MiB stack of FR-003 (FR-003, FR-015)

## Fuzzing (D-054)

- [ ] T017 `fuzz/targets/ts_parser.rs` and `module_resolution.rs`: TypeScript and JSX parsing, specifier resolution, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)
## Phase 5: closing

- [ ] T018 benchmarks of parsing speed and of the `examples/modules-200` graph (SC-002, SC-003)
- [ ] T019 coverage of `rtc-syntax` and `rtc-resolve` at 95 % (SC-001)

