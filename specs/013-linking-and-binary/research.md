# Research: 013 Linking and the executable

## R1. Static PIE with musl

- Decision: `-static-pie` with musl's `rcrt1.o`.
- Reason: full ASLR with no dynamic loader and no dependency on the host's libc.
- The executable has a `.dynamic` section, without libraries: `rcrt1.o` finds in it the relocations that it applies to
  the program before `main`.

## R2. Own linker

- Decision: `rt-link`, with the relocations and the relaxations of `wild` and its own phases in safe Rust, reduced to
  what rt emits (D-048, D-064).
- Reason: one linker for both targets and every host; no system compiler needed.
