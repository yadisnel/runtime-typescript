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
  module paths. The files left out are the back ends of Pulley, RISC-V and s390x, the calling convention of Winch, the
  Windows unwind formats, the fast register allocator of `regalloc2`, the incremental cache, `souper`, the disassembler,
  chaos mode and the fuzz generators.
- Replacements: `smallvec` by a type of the same interface over `Vec`; `bumpalo` by `Vec`; `hashbrown` by the standard
  maps and a small table for the maps whose comparison needs a context; `anyhow` by the error types of the callers;
  `libm` by the methods of `f32` and `f64`; `wasmtime-core` by `Vec` and its `TryReserveError`; the `log` calls and the
  compile-time counters are removed.
- Reason: a merged crate keeps the visibility rules of the originals without publishing their internals, and a generator
  crate used only by `build.rs` never reaches the `rt` executable.
- Tests: the unit tests of the originals, and the `precise-output` files of `cranelift/filetests` for x64 and aarch64,
  which compare the machine instructions chosen for each function. The part of those files written by the disassembler is
  not compared; the encoders have their own tests of bytes.
