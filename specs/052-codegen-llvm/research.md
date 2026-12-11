# Research: 052 LLVM code generation

## R1. LLVM as the one external component

- Decision: D-052.
- Reason: the design document chooses LLVM for release builds; its optimizer and code generators are what the performance targets of chapter 14 assume, and it cannot be rewritten as a crate.

## R2. Bitcode of the runtime

- Decision: ship the runtime as LLVM bitcode for release builds and as objects for development builds.
- Reason: LTO across the language boundary inlines runtime fast paths (allocation, preemption checks).
