# Specification 060: FFI with Rust crates and C libraries

**Branch**: `060-ffi` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M5 · **Source**: design document section 11.2; decisions D-046, D-051.

## Summary

To reuse system code (codecs, compression, specialized cryptography, search engines) a Rust crate is integrated with
the `#[rt::export]` attribute, which generates its TypeScript declarations; calls are direct, without serialization.
C libraries are integrated by declaring their signatures and calling them through the C ABI. A native library must
respect the shared-nothing model: no mutable global state shared between threads; one that cannot guarantee it is
marked `blocking` and isolated in the pool. The crate is compiled by the Rust toolchain for the build target and linked
into the executable.

## User stories

### Story 1: a Rust crate from TypeScript (P1)

As a developer, I want the `miniatura` example of section 11.2 to work with generated types.

Independent test: the example crate built and called from a route; the promise resolves with the thumbnail.

Acceptance scenarios:

1. Given `#[rt::export(blocking)] pub fn miniatura(png: &[u8], ancho: u32) -> Vec<u8>`, then `import { miniatura } from "crate:miniaturas"` has type `(png: Bytes, ancho: u32) => Promise<Bytes>`.

### Story 2: a C library (P2)

As a developer, I want to call a C function from a library installed on the build machine.

Independent test: calling `crc32` of zlib with a `.d.ts` declaration, static with musl.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-ffi.md` exists with its behaviour.
- **FR-002**: The `rt-export` proc-macro crate (over `rt-export-syn`, the imported `syn`, `quote` and `proc-macro2`, D-051) generates declarations into `.rt/types/crate/<name>.d.ts` and C-ABI shims.
- **FR-003**: Non-blocking exported functions are called directly on the core; they must not block (the stall detector of 002 reports them); `blocking` ones run on the pool and return promises.
- **FR-004**: Types map by `contracts/ffi-types.md`; unsupported types are `ffi::unsupported-type` with the supported alternatives.
- **FR-005**: Crates are built with the Rust toolchain of the host for the build target (`x86_64-unknown-linux-musl` and the rest), as static libraries with `panic = "unwind"`, so `catch_unwind` at each shim turns a panic into a thrown `Error`
  with code `ERR_NATIVE_PANIC`; with `panic = "abort"` a panic could not be caught and would end the process.
- **FR-006**: C libraries link statically with musl when a static archive exists; otherwise `build::dynamic-lib` suggests `--libc gnu` (013).
- **FR-007**: Crates from the registry are compiled once per version and target and cached (018).
- **FR-008**: A crate with mutable global state shared between threads is the author's responsibility; `rt check` warns with `ffi::static-mut` when the generated shim detects `static mut` or a `Mutex` in a non-blocking export's crate.

### Success criteria

- **SC-001**: The section 11.2 example works on both targets.
- **SC-002**: A direct FFI call costs no more than a C call (checked in generated code).
- **SC-003**: Every type of the mapping has a round-trip test.

## Edge cases

- A Rust panic in a blocking function: the promise rejects with `ERR_NATIVE_PANIC`.
- A crate built with a different ABI version: refused at link time with `ffi::abi-mismatch`.
