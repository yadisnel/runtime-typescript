# Tasks: 052 LLVM code generation

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US2] release runs of the strict suite, the 020 corpora and test262 wired into `cargo xtask ci`; fail first (FR-002, SC-001)
- [ ] T002 `crates/rtc-llvm-sys/tests/headers.rs`: every declaration matches the pinned LLVM-C headers; fail first (FR-008)

## Phase 2: the back end
- [ ] T003 [US1] `crates/rtc-codegen-llvm`, `crates/rtc-llvm-sys` and `crates/rt-cli/src/cmd/build.rs`: `LlvmBackend`, `Backend::compile_program (llvm)`, `rtc-llvm-sys`, `rt build --release`, `rt build --pgo-generate` (FR-001, FR-005, FR-007, FR-008)
- [ ] T004 `crates/rtc-codegen-llvm/src/insts.rs`: every IR instruction (FR-002)
- [ ] T005 `crates/rtc-codegen-llvm/src/exceptions.rs`: exceptions and frame pointers (FR-003)
- [ ] T006 `crates/xtask/src/toolchain.rs`: runtime and native library bitcode in the toolchain build (FR-004)
- [ ] T007 `crates/rtc-codegen-llvm/tests/`: LTO pipeline, parallel code generation and determinism test (FR-005)
- [ ] T008 debug information and `.rt_lines` through `rtc-codegen-common` (FR-006)
- [ ] T009 `scripts/build-llvm.sh`: LLVM of the `rustc` major version from pinned sources, X86 and AArch64 only, static libraries, version check against `rustc` (FR-008)

## Phase 3: closing
- [ ] T010 [US1] `docs/tracking.md`: release against development benchmark and build time measurement (SC-002, SC-003)
- [ ] T011 coverage of `rtc-codegen-llvm` and `rtc-llvm-sys` at 95 % (SC-001)
