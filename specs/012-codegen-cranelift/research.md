# Research: 012 Cranelift code generation

## R1. Exceptions in Cranelift

- Decision: Cranelift's `try_call` instruction and its exception tables, confirmed against the imported
  version at T001; the LSDA format is rt's own, read by `rt_personality`.
- Reason: zero-cost exceptions in development builds keep principle III.

## R2. Objects rather than JIT

- Decision: always produce object files and link them (013), even in development.
- Reason: the executable that runs in development is the same kind of artefact as in release; `rt dev` keeps the
  objects in the cache so relinking is incremental.

## R3. How Cranelift is imported

- Decision: the sources of Wasmtime v52.0.0 (`78604e5c`) enter as two crates (D-063). In both, the original crates are
  modules, their features are evaluated with only `std`, `unwind`, `x86` and `arm64` on, and paths between crates become
  module paths. The files left out are the back ends of Pulley, RISC-V and s390x, the object formats other than ELF, the
  Windows unwind formats, the inliner (008 inlines on the IR), the fast register allocator of `regalloc2`, the
  incremental cache, `souper`, the disassembler, chaos mode and the fuzz generators.
- Replacements: `smallvec` by a type of the same interface over `Vec`; `bumpalo` by `Vec`; `hashbrown` by the standard
  maps and by a table of open addressing for the map whose comparison needs a context; `anyhow` by a text in the error of
  the module; `libm` by the methods of `f32` and `f64`; `wasmtime-core` by `Vec` and its `TryReserveError`. rt has no
  logger, so the `log` calls check their types and print nothing. The compile-time counters are removed.
- Reason: a merged crate keeps the visibility rules of the originals without publishing their internals, and a generator
  crate used only by `build.rs` never reaches the `rt` executable.
- Tests: the unit tests of the originals, with a generator of numbers of a fixed sequence in place of `proptest` and
  `mutatis`, the tests of `cranelift-object` and 487 files of `cranelift/filetests`. These are the files that ask for an
  exact output of the machine instructions of x86_64 and aarch64 or of the optimizer, and those of the verifier. The part
  of a file written by the disassembler is not compared, because Capstone is not imported. The files that ask for a
  pattern (`filecheck`) and those that run the compiled function (`runtests`) are not imported; the corpus of T009 runs
  the code that rt generates.
