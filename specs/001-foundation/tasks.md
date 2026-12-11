# Tasks: 001 Foundation

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/](./contracts/).

Format: `[P]` can run in parallel with its neighbours; `[USn]` is the story. Paths are paths of this repository. Each
gate gets its failing test before it exists.

## Phase 1: setup

- [x] T001 `Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`: workspace, Rust 1.98.0 with its components and the four Linux targets, edition 2024, shared lints and profiles (FR-001, FR-002)
- [x] T002 `.cargo/config.toml`: offline, no registry source, `sccache` wrapper, `incremental = false`, linkers per target, `xtask` alias (FR-003)
- [x] T003 [P] `LICENSE` (MIT), `NOTICE`, `.gitignore` (FR-018, FR-019)
- [x] T004 [P] `crates/rt-names/src/lib.rs`: test reading every constant against D-001 and D-014 first, then the constants (FR-005)

## Phase 2: story 1, a workspace that builds offline (P1)

- [x] T005 [US1] `crates/xtask/tests/check_deps.rs`: fixtures with a foreign crate, a crate without an origin row, a GPL license, `rt-engine` with a dependency, `std::fs` in a crate without I/O and an npm reference; each must fail before T006 (FR-008)
- [x] T006 [US1] `crates/xtask/src/check_deps.rs`: the six checks, one message per finding (FR-008, SC-002)
- [x] T007 [US1] `crates/xtask/src/import.rs` and `origin.rs`: `cargo xtask import`, `origin --write` and `--check` with their tests on a fixture crate with a third-party dependency that must be replaced (FR-004, FR-017, FR-022, SC-004)
- [ ] T008 [US1] `scripts/test-linux.sh`: build and test the workspace offline in the Linux image, both targets (FR-004, SC-001)

## Phase 3: story 2, the gates (P1)

- [x] T009 [P] [US2] `crates/xtask/tests/fmt_lint.rs`: an unformatted file and a Clippy warning fail; then `src/fmt.rs` and `src/lint.rs` with `shellcheck` (FR-006, FR-007)
- [x] T010 [P] [US2] `crates/xtask/tests/test_cmd.rs` and `src/test_cmd.rs`: host and `--target` runs, exit codes (FR-009)
- [x] T011 [US2] `crates/xtask/tests/coverage.rs`: a fixture crate at 94 % branch coverage fails with crate and metric named; then `src/coverage.rs` without `sccache`, `summary.json` and HTML report (FR-010)
- [x] T012 [P] [US2] `crates/xtask/src/miri.rs` with its test on a fixture with an out-of-bounds read (FR-012)
- [x] T013 [P] [US2] `crates/xtask/src/suites.rs`: `strict-suite`, `differential`, `bench-reference` passing with "no suite yet" while their suite folder is absent and running the suite once it exists, with tests (FR-020)
- [x] T014 [P] [US2] `crates/xtask/src/specs.rs`: runs the three specification checks, with a test on a fixture specification with an orphan requirement (FR-021)
- [x] T015 [US2] `crates/xtask/src/ci.rs`: order of the constitution, stop at first failure, `--quick`, `target/xtask/ci.json`; test on the gate order (FR-011, SC-003)

## Phase 4: story 3, Linux from macOS and arm64 from x86_64 (P1)

- [x] T016 [US3] `scripts/tests/test_linux_test.sh`: missing Docker gives exit 2; inner exit code is returned; arm64 prints its target (FR-013)
- [x] T017 [US3] `docker/dev.Dockerfile`, `docker/seccomp-io-uring.json`, `scripts/fetch-pinned.sh` with versions and SHA-256 of every tool; Node.js 24 and the TypeScript compiler join with 003, as FR-014 says (FR-014)
- [x] T018 [US3] `scripts/test-linux.sh` with `--target` and `--no-io-uring` (FR-013)
- [ ] T019 [US3] run `cargo xtask ci --quick` through `scripts/test-linux.sh` on both targets and record the time in `docs/tracking.md` (SC-001, SC-003)

- [x] T020 [US3] `crates/xtask/tests/check_pinned.rs` with a contract row missing from the scripts, then `crates/xtask/src/check_pinned.rs` and every row of `contracts/pinned-tools.md` in `scripts/fetch-pinned.sh` and `e2e/compose.yaml` (FR-024)

## Phase 5: story 4, continuous integration (P2)

- [x] T021 [US4] `crates/xtask/tests/workflows.rs`: an action pinned by tag fails; then `src/workflows.rs` (FR-016)
- [x] T022 [US4] `.github/workflows/ci.yml`: jobs `gates-x64` and `gates-arm64`, `sccache` cache, coverage upload, actions pinned by SHA; checked with `cargo xtask check-workflows` (FR-015)

## Phase 6: story 5, origin and names (P2)

- [x] T023 [US5] `docs/origin.md` regenerated and checked by `cargo xtask origin --check` inside `check-deps` (FR-017, SC-004)
- [ ] T024 [US5] `cargo xtask ci` on a clean clone of both targets; coverage of `xtask` and `rt-names` at 95 % (SC-001, SC-002)

## Security review (D-054)

- [x] T025 `crates/xtask/tests/fuzz.rs`: a fixture parser with a planted crash is found within 60 s and becomes a regression test; fail first (FR-023, SC-005)
- [x] T026 `crates/xtask/src/fuzz.rs` and `crates/xtask/src/libfuzzer.rs`: libFuzzer built from the pinned LLVM `compiler-rt`, SanitizerCoverage flags, corpora, minimization, corpus replay under Miri, the gate entry (FR-023)

## Phase 7: imported test corpora

- [x] T027 `crates/xtask/src/origin_doc.rs`, `check_deps.rs`, `origin.rs` and `cargo xtask origin --tree-hash`: inventory rows for a folder, with the SHA-256 of its tree checked by `check-deps`, and their tests in `tests/check_deps.rs` and `tests/import_origin.rs` (FR-017)
