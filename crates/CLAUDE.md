# CLAUDE.md — crates/

The root `CLAUDE.md` applies here in full. This folder is the Cargo workspace of rt: the compiler (`rtc-*`), the
runtime (`rt-engine`, `rt-gc`, `rt-abi`, `rt-runtime`), the native half of the standard library (`rt-std-*`), the CLI
(`rt-cli`), the shared names (`rt-names`) and `xtask`.

- Rust 1.98.0, edition 2024, every build through `sccache`. `cargo xtask ci --quick` before each commit of a lane;
  `cargo xtask ci` before closing a specification.
- `rt-engine` is the TeselaDB engine copied at a pinned commit (D-005). Every copied or imported file of any crate keeps
  its row in `docs/origin.md`; every fix adds a row to its "Fix log". Its micro-benchmarks never fall below the
  TeselaDB engine's on the same machine.
- Every `unsafe` block carries `// SAFETY:`; crates outside the list of the constitution carry
  `#![forbid(unsafe_code)]`.
- Logic that does not need I/O is written without I/O (state machines that take events and return actions), so it is
  tested on macOS without Docker. Only `rt-engine`, `rt-runtime`, `rt-std-*` with system access and `rt-cli` do I/O.
- No third-party crate (D-046). Before writing a generic piece, look for it in `../teseladb/teseladb/crates/` and then in
  `../viuzi-crates/crates/`, and copy it as an `rt-*` crate; import external code only when neither has it, following
  D-046. `cargo xtask check-deps` fails on any package outside the workspace.
- On macOS, `scripts/test-linux.sh` runs the Linux-only crates in Docker; arm64 runs with `qemu-aarch64` or on an arm64
  machine.
- Compiler diagnostics are English, with a stable code (`strict::dynamic-key`), the exact span, the reason and a
  suggested rewrite (016). A new diagnostic is added to the catalogue of 016 in the same change.
