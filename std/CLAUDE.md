# CLAUDE.md — std/

The root `CLAUDE.md` applies here in full. This folder is the TypeScript half of the standard library: one folder per
`rt:*` module (`collections/`, `text/`, `json/`, `ui/`…), written in rt's strict TypeScript and compiled together with
the user's program. The native half of each module, in Rust, lives in its `crates/rt-std-*` crate.

- Each public symbol matches its entry in the `contracts/api-<module>.md` of its specification, with the same
  signature, the same errors (`code` included) and the same complexity. A symbol that is not in a contract does not
  exist; a contract change comes first.
- Generic, hot code stays here so the compiler can specialize and inline it (principle V). Code that touches the system
  calls the native half through the module's `native.ts` declarations.
- Functions throw subclasses of `Error` with a stable `code`; the ones that often fail on a normal path also have a
  `try…` variant returning `Result` (D-011).
- Numeric parameters and results use the explicit types of `rt:num` (`i32`, `i64`…), never a bare `number` for a count,
  an index or a length.
- Tests live in `std/<module>/tests/` and run with `rt test std/`, in development and release builds. Coverage of 95 %
  per module.
- No file here imports anything outside `rt:*`, the web standards and the language core.
