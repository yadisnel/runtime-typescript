# Research: 010 ABI and value representation

## R1. Platform calling convention

- Decision: System V and AAPCS64 for every function.
- Reason: FFI (060) and runtime calls need no adapters; Cranelift and LLVM both emit it.

## R2. `undefined` as address 8

- Decision: two sentinels in the null page.
- Reason: TypeScript distinguishes `null` and `undefined`; both fit in one pointer without a tag because the first
  page is never mapped.

## R3. Core context in thread-local storage

- Decision: initial-exec TLS, as the engine already uses (`util/initial_exec_tls.rs`).
- Reason: one instruction to reach the core context, no extra parameter in every call.
