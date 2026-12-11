# Specification 052: LLVM code generation

**Branch**: `052-codegen-llvm` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M4 · **Source**: design document sections 4.1 (LLVM in release, LTO with the standard library) and 6.1 (`rt build --release`); decisions D-046, D-052.

## Summary

Release builds generate code with LLVM, the one external component rt keeps without turning it into a crate
(D-052). The IR of 009 is translated to LLVM IR through rt's own declarations of the LLVM-C API, joined with the
bitcode of the runtime and of the standard library's native crates, optimized as one program with link-time
optimization, and turned into machine code for x86_64 or aarch64. LLVM 21 is built from pinned sources in the toolchain
image and linked statically into `rt`, so users install nothing. The semantics are those of development builds; only
overflow checks differ (004). Unwind tables, frame pointers, `.rt_lines` and DWARF are produced as in 012 and 017, and
linking stays with `rt-link` (D-048).

## User stories

### Story 1: the fastest executable (P1)

As someone who deploys, I want `rt build --release` to produce the fastest code rt can make.

Independent test: the benchmarks of 057 in release against development builds and against axum.

### Story 2: the same behaviour as development (P1)

As a developer, I want release executables to pass every test that development builds pass.

Independent test: the strict suite, the corpora of 020 and the selected test262 in release builds.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-llvm.md` exists with its behaviour.
- **FR-002**: Every IR instruction lowers to LLVM IR with the semantics of `contracts/lowering.md` of 012, overflow checks excluded (release wraps, 004 FR-006).
- **FR-003**: Exceptions lower to `invoke` and `landingpad` with `rt_personality`; frame pointers are kept (`frame-pointer=all`).
- **FR-004**: The runtime crates and the native standard library are built to LLVM bitcode with the toolchain's `rustc`, whose LLVM major version matches the pinned LLVM, so LTO crosses from TypeScript into Rust.
- **FR-005**: Optimization uses the `O3` pipeline, full LTO by default, `thin` on request, and code generation in parallel units; the output is deterministic.
- **FR-006**: Debug information and `.rt_lines` follow 017; `--strip` keeps `.rt_lines`.
- **FR-007**: `--pgo-generate` and `--pgo` implement instrumented profile-guided optimization with LLVM's profile runtime, built with the same pinned LLVM.
- **FR-008**: LLVM, at the release of the same major version as the LLVM of the pinned `rustc` (read from `rustc -vV`; 21 when
  D-052 was written), is built from its release sources, pinned by SHA-256 in `scripts/fetch-pinned.sh`, inside the toolchain image (058), with only the X86 and AArch64 targets, and linked statically into `rt`; `rtc-llvm-sys` declares only the LLVM-C functions rt calls, checked against the pinned headers.

### Success criteria

- **SC-001**: The strict suite, the 020 corpora and the selected test262 pass in release builds on both targets.
- **SC-002**: Release builds are at least 30 % faster than development builds on the `rest-api` scenario.
- **SC-003**: Release build of `examples/fullstack` under 60 s on 16 host cores.

## Edge cases

- An LLVM major version that differs from `rustc`'s: detected when the toolchain is built (058) and refused.
- A profile from an older build: functions without matching profiles are optimized without it and the build prints how many matched.
