# Tasks: 013 Linking and the executable

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: copied and imported code (D-046)

- [x] T001 `crates/rt-link`: import the relocations of `wild` from a pinned commit, their tests first, and write around them the link of static and dynamic PIE for x86_64 and aarch64 (D-065); the readers of `object` and `gimli` added to `crates/rt-object` and `crates/rt-dwarf`, which 012 T001 creates with the writers (D-063) (FR-001, SC-001)

## Phase 2: story 1, static executables (P1)

- [ ] T002 [US1] `e2e/tests/static_binary.rs`: build `examples/hello` for both targets, check that there is no interpreter and no needed library, run in `FROM scratch`; fail first (FR-003, FR-006, SC-001)
- [x] T003 [US1] `crates/rtc-link/src/inputs.rs`: input list of FR-002 (FR-002)
- [x] T004 [US1] `crates/rtc-link/src/link.rs`: the in-process call of `rt-link` with the options of `contracts/link-command.md` (FR-001, FR-003)
- [x] T005 [US1] `crates/rtc-link/src/sections.rs` and `manifest.rs`: the seven extra sections and the manifest (FR-004)
- [ ] T006 [US1] `crates/rt-start` and `crates/rt-runtime/src/start.rs`: startup from `_start`, with the types and the roots of the program object, `Roots::program` (FR-005)
- [x] T007 [US1] `crates/rtc-link/src/dist.rs`: `dist/` layout, `--strip`, `--split-debuginfo` (FR-007, FR-008)
- [x] T008 [US1] `crates/rtc-link/src/inputs.rs`: missing target error with the install line (FR-006)

## Phase 3: story 2, glibc (P2)

- [ ] T009 [US2] `crates/rtc-link/tests/`: glibc link test on Ubuntu 22.04 and 24.04 images (FR-003)

## Phase 4: speed and reproducibility

- [ ] T010 `docs/tracking.md`: link skipping and full relink from cached objects in development builds, with its benchmark (FR-009, SC-004)
- [ ] T011 `e2e/tests/static_binary.rs`: the same project built by two toolchains in different folders, each with its cache, gives the same bytes (FR-010, SC-003)
- [ ] T012 size of the `fullstack` release executable recorded (SC-002)
- [ ] T013 coverage of `rtc-link` at 95 % (SC-001)

## Security review (D-054)

- [ ] T014 SBOM generation and embedding in `crates/rtc-link/src/sbom.rs`, schema validation test and `--rt-sbom` in `crates/rt-runtime/src/start.rs` (FR-011, SC-005)
