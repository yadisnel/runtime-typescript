# Tasks: 016 Diagnostics

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, the engine (P1)

- [x] T001 [US1] `crates/rtc-diag/tests/terminal.rs`, `json.rs`, `sarif.rs`: snapshot tests including multi-line spans, tabs, wide characters, dependency files; fail first (FR-001, FR-002, FR-003)
- [x] T002 [US1] `crates/rtc-diag/src/diagnostic.rs` and renderers (FR-001, FR-002, FR-003)
- [x] T003 [US1] `crates/rtc-diag/src/diagnostic.rs`: ordering, deduplication and the 100-per-file limit (FR-007)
- [x] T004 [US1] warnings and `--deny-warnings` (FR-008)

## Phase 2: catalogue (P1)

- [x] T005 [US1] `crates/rtc-diag/build.rs`: generated code enum, failure on missing entries (FR-004)
- [ ] T006 [US1] M1, once 015 exists: `crates/rtc-diag/catalogue/`: catalogue entries for every code of 003, 004, 006, 007 and 015, with examples; the codes of later specifications are added by the task of each specification that introduces them, and the build check of T005 fails while one is missing (FR-005)
- [x] T007 [US1] `crates/rt-cli/tests/catalogue.rs` and `crates/rtc-tests/catalogue/`: every catalogue code has a program that produces it, in its page or in another suite, with its expected output (SC-001)

## Phase 3: story 2, explain and fix (P2)

- [x] T008 [US2] `rt explain` and `rt explain --list` with tests that the examples compile as stated (FR-006)
- [x] T009 [US2] `crates/rtc-hints/src/rewrites.rs`, `crates/rtc-diag/src/fix.rs` and `crates/rt-cli/src/cmd/fix.rs`: the rewrites of `contracts/rewrites.md` and `rt fix`, with a test per rewrite (FR-009, SC-002)
- [x] T010 [US2] prose check of the explanation pages wired into `scripts/check-prose.sh` (FR-010, SC-003)
- [ ] T011 coverage of `rtc-diag` at 95 % (SC-001)

## Development with AI agents (D-055)

- [x] T012 `crates/rtc-tests/habits/`, `crates/rtc-tests/std/` and `crates/rt-cli/tests/habits.rs`: habit programs for React, Next.js, Express and Node, Prisma, Drizzle, Knex and zod with expected diagnostics; fail first (FR-011, SC-004)
- [x] T013 `habit::` catalogue entries and their detection in `crates/rtc-hints/src/habits.rs`, as `contracts/habits.md` says (FR-011)
- [x] T014 `catalogue/equivalents.toml` with 300 rows, `rt explain --from` and the compile test of every example (FR-012)
