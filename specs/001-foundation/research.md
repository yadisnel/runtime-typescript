# Research: 001 Foundation

## R1. Gates as an `xtask` crate

- Decision: one Rust binary, `crates/xtask`, invoked through the alias `cargo xtask` in `.cargo/config.toml`.
- Reason: the gates must behave the same on every machine; a Rust program has no shell portability issues and can
  parse `Cargo.lock`, `docs/origin.md` and coverage data with the standard library.
- Alternatives: a Makefile (shell differences, weak parsing); the Bash scripts of TeselaDB (harder to test).

## R2. No third-party crates

- Decision: D-046: workspace crates only, with copies and imports recorded in `docs/origin.md`, and `net.offline = true`.
- Reason: principle IX; owned code can be optimized and fixed here, and the register shows where each file came from.

## R3. Coverage instrument

- Decision: `-C instrument-coverage` with `llvm-profdata` and `llvm-cov` from `llvm-tools-preview`, branch coverage
  with `-Z coverage-options=branch` replaced by the stable `-C coverage-options=branch` of Rust 1.98, checked with
  Context7 at task T016.
- Reason: the same instrument TeselaDB uses; it reports lines, functions and branches per crate.

## R4. Linux image

- Decision: `docker/dev.Dockerfile` from `ubuntu:24.04` pinned by digest, with a custom seccomp profile that adds the
  three `io_uring` system calls to Docker's default profile.
- Reason: Docker's default profile blocks `io_uring`; the runtime needs it in tests, and also has to be tested with it
  blocked, which the default profile gives.

## R5. Continuous integration

- Decision: GitHub Actions with hosted `ubuntu-24.04` and `ubuntu-24.04-arm` runners (D-031).
- Reason: the repository is on GitHub; hosted arm64 runners avoid emulation for the arm64 gate.
