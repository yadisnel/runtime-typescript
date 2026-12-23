# Specification 001: Foundation

**Branch**: `001-foundation` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**: security review of 11-12-2026 (D-054); design
document chapters 1, 4.1 and 16; decisions D-001, D-002, D-003, D-015, D-031, D-038, D-046.

## Summary

This specification creates the Cargo workspace of rt inside the single repository, pins the Rust toolchain, builds
the tool that copies and imports code into the workspace (D-046), writes the origin register and installs every quality gate of the constitution as
`cargo xtask` commands that run the same way on a developer machine and in GitHub Actions. When it closes, an empty
workspace with the `rt-names` crate builds without network access on `linux-x64` and `linux-arm64`, every gate passes,
and the macOS machine of the owner runs the Linux-only gates in Docker.

## User stories

### Story 1: a workspace that builds offline (P1)

As an rt developer, I want a Cargo workspace with the pinned toolchain and no third-party crate, so that the
repository builds from a clean clone without network access.

Why this priority: every other specification adds crates to this workspace.

Independent test: clone the repository, disconnect the network, run `cargo build --workspace --offline` and
`cargo test --workspace --offline` inside the Linux image.

Acceptance scenarios:

1. Given a clean clone and no network, when `cargo build --workspace` runs in the Linux image, then it builds with no
   warning.
2. Given `Cargo.lock`, when `cargo xtask check-deps` runs, then every package is a workspace member and every copied or
   imported file has its row in `docs/origin.md`.

### Story 2: the gates of the constitution (P1)

As an rt developer, I want one command per gate and one command that runs them all in the order of the constitution,
so that no change is merged without passing them.

Why this priority: without gates, quality depends on memory.

Independent test: add on purpose a crate from crates.io, a `std::fs` call in a crate without I/O, an npm
reference in a product path and an unformatted file; `cargo xtask ci --quick` fails with one message per problem.

Acceptance scenarios:

1. Given a crate whose branch coverage is 94 %, when `cargo xtask coverage --min 95` runs, then it fails and names the
   crate and the metric.
2. Given a clean tree, when `cargo xtask ci` runs, then each gate prints its name, its duration and `ok`, in the order of
   the constitution.

### Story 3: Linux from macOS and arm64 from x86_64 (P1)

As the owner working on a Mac, I want the Linux-only gates to run in Docker with the same commands, and the arm64 tests
to run under emulation, so that every change is checked on both targets before it is pushed.

Why this priority: Linux is the only platform (D-002) and the owner's machine is a Mac.

Independent test: on macOS, run `scripts/test-linux.sh --target linux-arm64 -- cargo test -p rt-names`.

Acceptance scenarios:

1. Given macOS with Docker, when `scripts/test-linux.sh` runs, then the tests run in the pinned Linux image with the
   repository mounted, `sccache` shared and the exit code of the inner command returned.
2. Given an x86_64 host, when the target is `linux-arm64`, then the tests run under `qemu-aarch64` and print the target.

### Story 4: continuous integration on GitHub (P2)

As the owner, I want workflows in `yadisnel/runtime-typescript` that run the same gates on x86_64 and arm64 runners, so
that a pull request shows the result of every gate.

Why this priority: local gates come first; CI repeats them.

Independent test: run the workflow file through `actionlint` and run the same steps locally with `cargo xtask ci`.

Acceptance scenarios:

1. Given a pull request, when the workflow runs, then the jobs `gates-x64` and `gates-arm64` run `cargo xtask ci` and
   upload the coverage report.
2. Given the workflow files, when `cargo xtask check-workflows` runs, then they pass `actionlint` and pin every action
   by commit SHA.

### Story 5: the origin register and the names (P2)

As the owner, I want every external line of code registered with its source, version and license, and every
user-visible name kept in one crate, so that licensing is auditable and a rename is one change.

Why this priority: the engine copy of 002 depends on the register existing.

Independent test: add a crate to `Cargo.lock` without its row; `check-deps` fails and names it.

Acceptance scenarios:

1. Given `cargo xtask origin --write`, when it runs, then the inventory tables of `docs/origin.md` list every copied
   and imported file with its source commit, license and SHA-256.
2. Given the `rt-names` crate, when a test reads every constant, then each one matches D-001 and D-014.

## Requirements

### Functional requirements

- **FR-001**: The repository root has `Cargo.toml` with a workspace whose members are `crates/*` and `crates/xtask`,
  `resolver = "3"`, edition 2024, `rust-version = "1.98"`, shared lints (`unsafe_code = "forbid"` by default,
  `missing_docs = "warn"`, Clippy `pedantic` with the exceptions listed in `clippy.toml`) and release, toolchain
  (D-079) and test profiles.
- **FR-002**: `rust-toolchain.toml` pins Rust 1.98.0 with the components `rustfmt`, `clippy`, `llvm-tools-preview` and
  `rust-src` (Miri exists only on nightly, see FR-012), and the targets `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`,
  `aarch64-unknown-linux-gnu` and `aarch64-unknown-linux-musl`.
- **FR-003**: `.cargo/config.toml` sets `net.offline = true`, no registry source, `rustc-wrapper =
  "sccache"`, `incremental = false`, and the linkers for the four Linux targets.
- **FR-004**: `Cargo.lock` lists only workspace packages (D-046); the repository builds and tests with no network
  access.
- **FR-005**: The crate `rt-names` holds every user-visible name as a constant: product name, CLI name, module
  prefixes (`rt:`, `rtx:`, `crate:`), manifest and lock file names, default registry address, reserved URL prefix
  `/_rt/`, environment variable prefix `RT_` and the target names `linux-x64` and `linux-arm64`.
- **FR-006**: `cargo xtask fmt` runs `cargo fmt --check` and, once 063 exists, `rt fmt --check std/ registry/ examples/`.
- **FR-007**: `cargo xtask lint` runs `cargo clippy --workspace --all-targets -- -D warnings`, `shellcheck` on every
  shell script and, once 063 exists, `rt lint std/ registry/ examples/`.
- **FR-008**: `cargo xtask check-deps` fails, with one message per finding, when: a package of `Cargo.lock` is not a
  workspace member (it has a `source`); `crates/rt-engine` declares a dependency (002 FR-004); a file of a copied or
  imported crate has no row in an inventory table of `docs/origin.md`, or a file recorded as `kept` no longer has its
  recorded SHA-256; an imported crate lacks a `LICENSE*` file, or a `NOTICE` when its license includes Apache-2.0; the
  `license` of a copied or imported crate has an identifier outside D-046 (`MIT`, `Apache-2.0`, `LLVM-exception`,
  `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `CC0-1.0`, `Unicode-3.0`, `LicenseRef-public-domain`); a crate whose
  `Cargo.toml` declares `[package.metadata.rt] io = false` uses `std::fs`, `std::net`, `std::process`, `std::thread`
  or `std::time::SystemTime`; the root of a crate does not forbid `unsafe` and no decision allows it there, or a crate
  that a decision allows it in one folder lifts the lint outside that folder (D-067); a product path (`crates/`, `std/`, `registry/`, `examples/`, `editors/`, `e2e/`, outside
  test fixtures) holds `package.json`, a JavaScript lock file or `node_modules`, or a source file with a call to the
  `require` of Node or an `npm:` import; a member called `require`, as the one of `rt:config`, is not one. Mentions of npm in documentation, diagnostics and the alternatives table of 006 are not
  references.
- **FR-009**: `cargo xtask test` runs `cargo test --workspace` and, once 055 exists, `rt test std/ registry/ examples/`,
  for the host target or for `--target linux-x64|linux-arm64`, with `--musl` for the musl target, and with
  `--reactor-backend io_uring|epoll|linux-aio` to run every test executable with a `HOME` whose engine configuration
  selects that backend. It builds the test executables first and runs each one in its crate's folder. A test program
  that a script drives is run through the command its crate declares in `[package.metadata.rt.test-drivers]`, with
  `{bin}` replaced by the executable; drivers apply on Linux, and on another host the program, empty there like every
  Linux-only test, runs by itself. Then each shell test `scripts/tests/*.sh` runs with `bash`.
- **FR-010**: `cargo xtask coverage --min <n>` builds without `sccache` with the nightly toolchain of FR-012,
  because branch coverage (`-C instrument-coverage -Z coverage-options=branch`) is not available on the stable
  compiler; the product is never built with it. It runs the tests, merges the profiles with the `llvm-tools` of that
  toolchain, and fails when a crate or `std/` module has lines, functions or branches below `n` percent, naming the
  crate and the metric; it writes `target/coverage/summary.json` and an HTML report.
- **FR-011**: `cargo xtask ci` runs the gates of the constitution in order, stops at the first failure, and prints
  each gate's name, duration and result; `--quick` runs format, lint, `check-deps` and tests only.
- **FR-012**: `cargo xtask miri` runs Miri on the modules without FFI of `rt-engine`, `rt-gc` and `rt-abi`, with the nightly
  toolchain `nightly-2026-08-26` and its `miri` component; that toolchain is used for this gate only and never builds
  the product.
- **FR-013**: `scripts/test-linux.sh [--target linux-x64|linux-arm64] -- <command>` runs a command in the pinned Linux
  image (`docker/dev.Dockerfile`, base image pinned by digest), with the repository mounted read-write, the `sccache`
  directory shared, `io_uring` allowed by a seccomp profile of the repository, and arm64 under `qemu-aarch64` when the
  host is x86_64.
- **FR-014**: `docker/dev.Dockerfile` builds the Linux image of the gates from a Debian base image pinned by
  digest, with Debian packages from a `snapshot.debian.org` date: the Rust toolchain of FR-002 and the nightly of
  FR-012, `sccache`, `shellcheck`, `actionlint`, `qemu-user-static`, a C and C++ compiler with the cross compilers of
  both targets, and the Python 3 of that snapshot (3.13) for the specification checks. Every downloaded tool has its
  version and SHA-256 in `scripts/fetch-pinned.sh`. The tools of later specifications (LLVM for 052, Node.js and the
  TypeScript compiler for 003, 007 and 020, the browsers and services of the system tests) join the image in the task
  of the specification that first uses them, as rows of `contracts/pinned-tools.md`.
- **FR-015**: `.github/workflows/ci.yml` runs on pull requests and on pushes of `v*` tags, with the jobs `gates-x64`
  (`ubuntu-24.04`) and `gates-arm64` (`ubuntu-24.04-arm`) that run `cargo xtask ci`, cache `sccache` and upload the
  coverage summary; every action is pinned by commit SHA.
- **FR-016**: `cargo xtask check-workflows` runs `actionlint` on `.github/workflows/` and fails when an action is not
  pinned by a 40-character commit SHA.
- **FR-017**: `cargo xtask origin --write` regenerates the generated tables of `docs/origin.md` from `Cargo.lock` and
  the copied and imported crates; `cargo xtask origin --check` fails when the file differs from what `--write` would
  produce. An inventory row whose destination ends in `/` covers every file of that folder, for imported test
  corpora: its SHA-256 is that of the folder's tree (`cargo xtask origin --tree-hash <folder>`, over the lines
  `<path>\t<SHA-256>` in byte order), and `check-deps` checks it when the row is `kept`.
- **FR-018**: The repository has `LICENSE` with the MIT license and `NOTICE` (D-015); every crate declares `MIT` in
  `Cargo.toml` except `rt-engine`, which declares `MIT AND Apache-2.0 AND BSD-2-Clause` and keeps its `LICENSE-APACHE`
  and `NOTICE`.
- **FR-019**: `.gitignore` excludes `target/`, `.sccache/`, `dist/`, `.rt/` and editor folders.
- **FR-020**: `cargo xtask strict-suite`, `cargo xtask differential` and `cargo xtask bench-reference` exist from
  this specification. While the folder of their suite does not exist (`crates/rtc-tests/strict/` of 003,
  `crates/rtc-tests/differential/` of 020, `bench/scenarios/reference/` of 057) each prints "no suite yet" and passes;
  once the folder exists the suite runs and its result is the gate's. `ci` runs them in the order of the
  constitution.
- **FR-021**: The specification checks (`scripts/check-traceability.sh`, `scripts/check-api.sh`,
  `scripts/check-prose.sh`) run as the gate `cargo xtask specs`, the last gate of `ci`.

- **FR-022**: `cargo xtask import <source> --commit <sha> --into <crate>` copies a crate of TeselaDB or `viuzi-crates`, or
  imports a reference implementation from a git commit, renames it, removes its third-party dependencies from its
  `Cargo.toml` (each must be replaced before the crate builds), keeps its license files, brings its tests, and writes
  the file inventory to `docs/origin.md`.
- **FR-023**: `cargo xtask fuzz <target> [--time <s>]` runs coverage-guided fuzzing on the stable
  toolchain: targets build with the stable codegen options `-C passes=sancov-module` and `-C llvm-args` for
  SanitizerCoverage, with debug assertions and overflow checks on, and link libFuzzer built from the `compiler-rt` of
  the pinned LLVM source tree of D-052, so no nightly flag and no third-party crate is needed. AddressSanitizer needs a
  nightly flag and is not used; the unsafe code of the fuzzed crates is covered instead by replaying every corpus under
  `cargo xtask miri`, except those of the targets that load compiled programs with `rtc-codegen-harness`, whose machine
  code Miri does not interpret. Each target has a committed seed corpus under `fuzz/corpus/<target>/`, every crash is minimized
  and saved as a regression test, an input that runs longer than 10 seconds is a failure saved the same way (unminimized)
  and fails the replay too, and `cargo xtask fuzz --all --time 60` is a gate of `cargo xtask ci`; each target runs
  24 hours on both architectures before its specification closes.
- **FR-024**: Every outside tool, test corpus and service image that a task runs has its row in
  `contracts/pinned-tools.md` with the specifications that use it and its pin. `cargo xtask check-pinned` fails when a
  row used by a specification that has started (at least one ticked task) is missing from `scripts/fetch-pinned.sh`
  or `e2e/compose.yaml`, or is pinned there without a SHA-256 or digest.

### Success criteria

- **SC-001**: From a clean clone without network, `cargo xtask ci --quick` passes on `linux-x64` and `linux-arm64`.
- **SC-002**: Each of the six faults of story 2 (foreign crate, crate without a row, license outside the list, `std::fs`
  in a crate without I/O, npm reference, unformatted file) makes `cargo xtask ci --quick` fail with a message that names
  the file or the crate.
- **SC-003**: `cargo xtask ci --quick` on the empty workspace takes less than 60 s with a warm `sccache`.
- **SC-004**: `docs/origin.md` passes `cargo xtask origin --check` and lists every crate of `Cargo.lock`.
- **SC-005**: Every fuzz target listed by the specifications runs in the gate, and a planted crash in a fixture parser is found and turned into a regression test within 60 s.

## Edge cases

- A copied or imported file edited without its fix-log row: `check-deps` names the file and asks for the row.
- A host without Docker: `scripts/test-linux.sh` exits with code 2 and tells the user that Docker is required.
- A host without `binfmt_misc` for arm64: `scripts/test-linux.sh --target linux-arm64` registers `qemu-aarch64` through
  the image's `tonistiigi/binfmt` step, pinned by digest, and fails with a clear message if registration is refused.
