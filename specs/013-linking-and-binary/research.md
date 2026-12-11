# Research: 013 Linking and the executable

## R1. Static PIE with musl

- Decision: `-static-pie` with musl's `rcrt1.o`.
- Reason: full ASLR with no dynamic loader and no dependency on the host's libc.

## R2. Own linker

- Decision: `rt-link`, imported from `wild` and reduced to what rt emits (D-048).
- Reason: one linker for both targets and every host; no system compiler needed.
