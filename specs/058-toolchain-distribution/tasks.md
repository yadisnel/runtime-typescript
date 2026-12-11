# Tasks: 058 Toolchain distribution

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `scripts/tests/`: installation tests on the five distributions and tamper tests; fail first (FR-004, SC-001, SC-003)
- [ ] T002 [US2] `scripts/tests/`: reproducibility test in two containers; fail first (FR-003, SC-002)
- [ ] T003 [US3] `scripts/tests/`: upgrade and rollback tests; fail first (FR-007)

## Phase 2: distribution
- [ ] T004 [US1] `scripts/install.sh`, `crates/rt-cli/src/cmd/upgrade.rs` and `crates/xtask/src/toolchain.rs`: `install.sh`, `rt upgrade`, `rt upgrade --rollback`, `toolchain archive`, `cargo xtask toolchain`, `cargo xtask release`, `Dockerfile examples` (FR-001, FR-002, FR-003, FR-004, FR-006, FR-007)
- [ ] T005 `crates/xtask/src/toolchain.rs`: archive contents for both targets and both libc variants (FR-002)
- [ ] T006 Vault pipe for the signing key in `crates/xtask/src/sign.rs` (FR-005)
- [ ] T007 owner authorization prompt in `cargo xtask release` (FR-006)
- [ ] T008 `crates/xtask/src/toolchain.rs`: license notices in release executables (FR-008)

## Security review (D-054)

- [ ] T009 the `release SBOM` and provenance in `crates/xtask/src/release.rs`, verification option in `install.sh` (FR-009, SC-004)
## Phase 3: closing

- [ ] T010 coverage of `crates/xtask/src/{toolchain.rs, release.rs, sign.rs}` and `crates/rt-cli/src/cmd/upgrade.rs` at 95 % of lines, functions and branches (SC-001)
