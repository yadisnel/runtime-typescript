# Research: 012 Cranelift code generation

## R1. Exceptions in Cranelift

- Decision: Cranelift's `try_call` instruction and its exception tables, confirmed against the imported
  version at T001; the LSDA format is rt's own, read by `rt_personality`.
- Reason: zero-cost exceptions in development builds keep principle III.

## R2. Objects rather than JIT

- Decision: always produce object files and link them (013), even in development.
- Reason: the executable that runs in development is the same kind of artefact as in release; `rt dev` keeps the
  objects in the cache so relinking is incremental.
