# The rt constitution

<!--
Impact report of 2.2.0, 11-12-2026. Principle VII adds fuzzing of every parser of untrusted input and memory
safety checks in release builds; the gates now run `cargo xtask fuzz` (D-054). The affected specifications (001, 008, 011
and the specifications of each parser) changed in the same commit.

Impact report of 2.1.0, 11-12-2026. Principle III and IX name LLVM again as the release back end, the one external
component of rt, used through own bindings and not turned into a crate (D-052, replacing D-047). The affected
specifications (005, 012, 052 and 058) changed in the same commit.

Impact report of 2.0.0, 11-12-2026. Principle IX is redefined: rt has no third-party dependency (D-046); release builds
used Cranelift with rt's own optimization passes instead of LLVM (D-047, undone by 2.1.0); the gates check the inventory of copied and
imported code instead of a vendored allow-list. Affected specifications: 001, 005, 006, 012, 013, 017, 019, 021, 025,
032, 033, 036, 045, 046, 049, 052, 058, 060 and 068, changed in the same commit. There is no code yet, so no migration.

Impact report of 1.0.0. Version 1.0.0 is the initial ratification, dated 11-12-2026. Its source is the design document "rt.
A TypeScript runtime compiled to native code for high-performance web applications", version 0.1 of 7-12-2026. The
owner's instructions of 11-12-2026 complete it. The runtime is the TeselaDB engine copied and adapted to rt (D-005).
Linux is the only platform (D-002). One repository, yadisnel/runtime-typescript, holds the specifications (D-003).
Every document of the repository is in English (D-038). The license is MIT (D-015). Every function of the standard
library is specified. Every specification was created with this version, so there is no migration plan.
-->

rt is a runtime and a language for web applications and APIs. Code is written in a strict subset of TypeScript,
compiled ahead of time to machine code and linked with a runtime written in Rust that runs one thread per core and
shares no mutable memory between cores. The output is one static Linux executable. This constitution governs the
specifications, the plans, the tasks and the code of the repository `yadisnel/runtime-typescript`.

## Principles

Each principle binds every specification and every change of the repository. A principle changes only through an
amendment, as the governance section at the end describes.

### I. Strict mode: if the shape is not known at compile time, the program does not compile

- Every program rt accepts is valid TypeScript for the official TypeScript compiler, so the existing editors and
  formatters work unchanged.
- Every accepted construct has a static translation to native code. Whatever needs the shape of a value at run time
  (`any`, unnarrowed `unknown`, dynamic keys on objects, `delete`, `eval`, `new Function`, `with`, `Proxy`, prototype
  mutation, `require`, imports with a computed path) does not compile.
- Every rejection carries the exact line, the reason in plain words and a suggested rewrite (016).
- rt never installs or runs npm packages, natively or in an embedded engine. It does not provide the Node APIs
  either. The
  usual capabilities live in the standard library `rt:*`, in the web standards and in the rt registry.
- Every observable difference from JavaScript semantics has its row in `docs/js-divergences.md`, with its reason and
  its test.

### II. One core, one world

- The runtime starts one thread per core, pinned to its CPU. Each core owns its reactor, its heap, its collector, its
  arenas, its timers and its pools. A connection always lives on the core that accepted it.
- Cores share no mutable memory. They share only the code, the assets and the `comptime` constants, all immutable.
  Whatever goes from one core to another travels as a copied or moved message (`rt:core`).
- The hot path takes no lock shared between cores, makes no unbounded allocation and never blocks the core's thread
  with I/O or long computation. Blocking work runs on the separate thread pool (002).
- The runtime is the TeselaDB engine (`crates/teseladb-engine`), copied from a commit pinned in `docs/origin.md` and
  adapted to rt (002, D-005). From the copy on it is rt code and changes here with its tests.

### III. One compiler, one semantics

- There is no interpreter and no JIT. The same compiler produces development code (Cranelift) and release code (LLVM) from
  the same IR with the same semantics. `comptime` runs code built by that same compiler.
- A test passes the same way in development and release builds, on x86_64 and on arm64, or that is a defect.
- The language semantics are checked against a reference JavaScript engine with differential tests (020).

### IV. Linux on x86_64 and arm64

- The toolchain, the runtime and the executables it produces run on Linux, on x86_64 and aarch64 (D-002). The targets
  are `linux-x64` and `linux-arm64`, with static musl or dynamic glibc.
- Every function is tested on both targets before its specification closes; arm64 runs on real hardware or under
  `qemu-aarch64` in Docker.
- On macOS, the owner's machine, crates without I/O build and test natively; everything else is tested in Docker with
  `scripts/test-linux.sh` (D-002).

### V. Batteries included, web standards first

- What almost every web application needs is in `rt:*`: collections, text, JSON, time, networking, HTTP, SQL, caching,
  cryptography, authentication, validation, UI, i18n, mail, logs, metrics, traces, tests, CLI and configuration.
- When a standard web API exists (`fetch`, `Request`, `Response`, `URL`, streams, `TextEncoder`, `crypto.subtle`), rt
  implements that API and does not invent another one.
- Generic, hot library code is written in strict TypeScript so the compiler can specialize it. Code that touches the
  system (network, disk, cryptography, TLS) is written in Rust.
- `rt:*` modules follow the runtime's semantic versioning. An API is deprecated at least one major version before it
  goes. New APIs enter `rtx:*` and move to `rt:*` once stable (040).

### VI. Secure by default

- Every value interpolated in JSX is escaped. Unescaped HTML requires `unsafeHTML()`.
- SQL is built only from parameterized templates; concatenating strings into SQL does not compile.
- Route and server-function input is validated by validators generated from the types.
- Actions carry CSRF protection. Cookies default to `Secure`, `HttpOnly` and `SameSite=Lax`. Responses carry the
  standard security headers. Every request has a body size limit and a time limit.
- There is no `eval`, no dynamic code loading and no package install script.

### VII. Verification before code (NON-NEGOTIABLE)

- In every `tasks.md` the tests of a story come before its implementation and are seen to fail.
- Coverage of lines, of functions and of branches of 95 % or more in every Rust crate and every TypeScript module of the standard
  library, measured per specification before it closes.
- Every strict-mode rule has a program that breaks it, with its exact diagnostic, and a program that follows it and
  compiles.
- Every function of `rt:*` and of the web standards has tests, in development and release builds.
- No test is skipped. A pointless test is deleted and a failing test is fixed.
- Every parser of untrusted input (source code, HTTP, TLS, certificates, URLs, JSON and the other data formats, the
  database and messaging protocols, images, fonts, CSS, Markdown) has a fuzz target with a seed corpus. Each target
  runs 24 hours on both architectures before its specification closes. Every crash becomes a regression test.
- Memory safety does not depend on the compiler being right: the checks that catch an escape-analysis defect stay on
  in release builds (011).

### VIII. Measured performance

- Every `plan.md` sets its budgets of latency, of memory or of compile time and the `bench/` scenario that measures them (p50,
  p99, p99.9).
- A change that makes a reference scenario more than 10 % worse is justified in its description or reverted.
- The targets of chapter 14 of the design document are `bench/` scenarios (057), measured against the same application
  written for Node, Bun and Rust with axum on the same machine.
- The copied runtime never falls below the TeselaDB engine on its micro-benchmarks, measured on the same machine; an
  imported crate never falls below the original it came from, measured with the same inputs.

### IX. No third-party dependencies

- A user application depends only on rt packages (strict TypeScript) and on Rust crates or C libraries through FFI
  (059, 060). npm does not exist on any path of the product.
- rt itself has no third-party dependency (D-046): `Cargo.lock` lists only workspace packages and the repository builds
  without network. Generic code comes from TeselaDB's crates, then from the company's common crates, copied as `rt-*`
  crates; what neither has is brought into the workspace from a pinned commit of a permissively licensed reference
  implementation, with its tests, its license files and a row per file in `docs/origin.md`. From the copy on it is rt
  code. LLVM is the one external component: release builds use it through rt's own bindings, built from pinned sources
  and linked into `rt`, without making it a crate (D-052). `cargo xtask check-deps` enforces the rest.
- Packages run no code at install time; if they generate code, they do it with `comptime` and the capabilities they
  declare.

### X. Nothing deferred

- No specification, no plan and no task leaves work "pending", "for later" or "out of scope for now". Whatever a task uncovers
  is finished in that task with its tests.
- The open questions of the design document are decided in `docs/decisions.md`. A new product decision takes the
  correct default, is recorded there and is implemented.
- The only exception is work that cannot run on the available machines; it is written down with what blocks it and
  closed as soon as the block lifts.

## Technical constraints

- Rust 1.98.0 pinned in `rust-toolchain.toml`, edition 2024. Crates carry `#![forbid(unsafe_code)]` except
  `rt-engine`, `rt-gc`, `rt-abi` and the crates and modules a decision allows; in every crate each `unsafe` block carries its
  `// SAFETY:` comment and Miri runs over its modules without FFI.
- The standard library is written in rt's strict TypeScript under `std/` and in Rust in the `rt-std-*` crates.
- Code, comments, error messages, compiler diagnostics, scripts, names, specifications, plans, tasks, the
  documentation and commit messages are written in English (D-038). The conversation with the owner is in Spanish.
- Linux 5.15 or later (D-004). I/O through io_uring, with epoll when the kernel or the container's seccomp profile does
  not allow io_uring, as in the TeselaDB engine.
- Every Rust build goes through `sccache`.
- The repository holds `crates/` (compiler, runtime, native standard library, CLI), `std/` (TypeScript standard
  library), `registry/` (the package registry, written in rt), `e2e/` (system tests), `bench/` (performance
  comparisons), `editors/` (editor extension), `examples/` (example applications), `specs/` and `docs/`.

## Development flow and quality gates

1. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `rt fmt --check std/` with
   `rt lint std/` once they exist (063).
2. `cargo xtask check-deps`: no package outside the workspace, an inventory row for every copied or imported file, the
   licenses of imported code. It also fails on any npm reference on a product path.
3. `cargo test --workspace` and `rt test std/`, on x86_64 and arm64.
4. `cargo xtask coverage --min 95` per crate and per `std/` module, then `cargo xtask fuzz --all --time 60` over every
   fuzz target.
5. `cargo xtask strict-suite`: the programs of every strict-mode rule with their exact diagnostic (003, 016).
6. `cargo xtask differential`: the differential tests against the reference engine (020).
7. `bench --scenario reference` when the change touches a hot path of the runtime, the compiler or the library.
8. `scripts/check-traceability.sh`, `scripts/check-api.sh` and `scripts/check-prose.sh` end in `OK`.

A change is merged only after every gate passes, in this order; the first failure stops the rest.

## Governance

- This constitution prevails over any other guide of the project. The atbion common rules of `CLAUDE.md` apply on top
  of it.
- An amendment is a written proposal with its reason, its impact on the specifications and its migration plan; it is
  reflected here with the impact report above.
- A removed or redefined principle raises the MAJOR version.
- A new principle or section raises the MINOR version.
- A clarification raises the PATCH version.
- Every `plan.md` has a "Constitution check" section with the result of each principle; a violation is accepted only
  with its row in "Complexity tracking".

Version 2.2.0, ratified on 11-12-2026, last amended on 11-12-2026.
