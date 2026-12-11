# Research: 020 Differential tests

## R1. Node 24 with type stripping

- Decision: D-023.
- Reason: it runs TypeScript files without a separate transpile step, so the program under test is byte-identical in
  both runs.
