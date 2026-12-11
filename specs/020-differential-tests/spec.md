# Specification 020: Differential tests

**Branch**: `020-differential-tests` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M1 · **Source**: design
document section 13.2 (differential tests for the compiler) and the risk "subtle semantic differences with JS" of 15.1;
decisions D-016, D-023.

## Summary

Differential tests compile a program with rt and run the same program as TypeScript in a reference engine, Node.js 24
LTS with type stripping (D-023), and compare their outputs. They catch the semantic differences that unit tests miss:
number formatting, string indexes, promise ordering, exception paths, sorting. The corpora are hand-written programs per
area and programs produced by a generator that only emits code inside the strict subset. Each documented divergence of
`docs/js-divergences.md` has a test that checks rt's side and records the engine's side. The reference engine is a
development tool of rt; it never runs in the product.

## User stories

### Story 1: every area compared with the reference engine (P1)

As a compiler developer, I want a corpus per area compared on every change, so that a semantic regression is caught
before merge.

Independent test: `cargo xtask differential` runs every corpus and reports per program `same`, `different` with a diff,
or `divergence` with its JD id.

Acceptance scenarios:

1. Given the `numbers` corpus, when run, then every program prints the same bytes under rt (development and release) and
   under the reference engine.
2. Given a program that differs and is not a listed divergence, when run, then the gate fails with the diff and the
   program path.

### Story 2: generated programs (P2)

As a compiler developer, I want random programs inside the subset, so that cases nobody thought of are compared.

Independent test: `cargo xtask differential --generate 10000 --seed 1` runs ten thousand generated programs; failures are
minimized and saved to `crates/rtc-tests/differential/found/`.

## Requirements

### Functional requirements

- **FR-001**: Corpora live in `crates/rtc-tests/differential/<area>/`, one program per file printing its results with
  `console.log`; the areas are `numbers`, `strings`, `arrays`, `collections`, `objects`, `classes`, `closures`, `async`,
  `generators`, `exceptions`, `json`, `dates`, `regexp`, `intl`, `iterators`, `typed-arrays`, `modules` and `stdlib-ts`
  (the `rt:*` modules written in TypeScript).
- **FR-002**: The runner compiles each program with rt in development and in release builds and runs it;
  then it emits the same program to JavaScript with the official TypeScript compiler (target ES2024, standard
  decorators lowered by the compiler, no type checking at this step) and runs the output in the reference engine.
  Running the TypeScript directly with type stripping is not used, because Node.js 24 rejects `enum`, parameter
  properties and decorators unless they are transformed. It compares standard output, standard error class (empty or
  not) and exit code.
- **FR-003**: `rt:*` imports resolve under the reference engine to the TypeScript sources of `std/` for modules written
  in TypeScript, and to stand-ins in `crates/rtc-tests/differential/shims/` for modules written in Rust; each stand-in
  has its own tests against rt.
- **FR-004**: A program annotated `// divergence: JD-NNN` must differ as the divergence describes and in no other way; the runner
  checks rt's output against `<program>.rt.out` and the engine's against `<program>.js.out`.
- **FR-005**: The generator emits well-typed programs inside the strict subset from a grammar of `contracts/generator.md`
  with sizes and seeds; every generated program passes the official compiler and rt's checker before running.
- **FR-006**: A failing generated program is minimized by delta debugging over its statements and expressions, then saved
  with its seed and the two outputs.
- **FR-007**: Integer-typed values of generated programs stay within ±2^53 (D-016).
- **FR-008**: The reference engine is fetched by `scripts/fetch-pinned.sh` at a pinned version with SHA-256 and runs only
  inside `cargo xtask differential`.

### Success criteria

- **SC-001**: Every corpus passes on both targets and builds.
- **SC-002**: 10^6 generated programs run without an unexplained difference before 020 closes; the count of programs
  per run on the gate is 10,000.
- **SC-003**: Every divergence of `docs/js-divergences.md` has its annotated program.

## Edge cases

- Timing-dependent output (`Date.now`, `Math.random`): forbidden in the corpora; the runner fails a program that prints
  different output on two runs of the same engine.
- Floating-point functions where ECMAScript allows implementation-defined precision (`Math.sin`): compared within 1 ulp
  through a `// float-tolerance` annotation.
