# Implementation plan: 001 Foundation

**Branch**: `001-foundation` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Create the workspace and its gates first, because every crate of every later specification is born inside them. The
gates live in `crates/xtask`, a Rust program, so they behave the same on the owner's Mac (through Docker), on a Linux
machine and in GitHub Actions.

## Technical context

- Language: Rust 1.98.0, edition 2024; Python 3.12 for the specification checks; Bash for `scripts/test-linux.sh`.
- Dependencies: none (D-046); `xtask` uses only the standard library.
- Testing: `cargo test`; shell tests of `scripts/` in `scripts/tests/`, written in Bash without dependencies.
- Platform: Linux x86_64 and aarch64; macOS through Docker (D-002).
- Constraints: no network at build time, every tool pinned by version and SHA-256.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | n/a | No language yet |
| II. One core, one world | n/a | No runtime yet |
| III. One compiler | n/a | No compiler yet |
| IV. Linux on x86_64 and arm64 | Complies | Both targets in the toolchain, the image and CI |
| V. Batteries included | n/a | No library yet |
| VI. Secure by default | Complies | Actions pinned by SHA, no network at build time |
| VII. Verification first | Complies | Each gate has its failing case before it exists |
| VIII. Measured performance | Complies | SC-003 bounds the gate time |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | The gates of the suites of 003, 020 and 057 exist now and fail until those suites exist |

## Structure

```text
Cargo.toml  Cargo.lock  rust-toolchain.toml  rustfmt.toml  clippy.toml  .cargo/config.toml
LICENSE  NOTICE  .gitignore
crates/rt-names/        crates/xtask/
docker/dev.Dockerfile   docker/seccomp-io-uring.json
scripts/test-linux.sh   scripts/fetch-pinned.sh   scripts/tests/
.github/workflows/ci.yml
fuzz/{corpus/, targets/}
crates/xtask/src/{fuzz.rs, libfuzzer.rs, check_pinned.rs}
```

## Performance budget

`cargo xtask ci --quick` under 60 s on the empty workspace with a warm cache (SC-003), measured by `ci` itself and
recorded in `docs/tracking.md`.

## Complexity tracking

None.
