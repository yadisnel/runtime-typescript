# Specification 015: Compile-time evaluation

**Branch**: `015-comptime` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M1 · **Source**: design
document section 3.5, sections 8.5 and 11.3; decisions D-020.

## Summary

`comptime(() => …)` runs TypeScript during the build and stores the result as a constant in the executable: route
tables, configuration, the content of static pages, lookup tables. It replaces many uses of the dynamic metaprogramming
the strict mode forbids. The function is compiled by the same compiler (Cranelift, for the host) and run in a child
process confined by seccomp and Landlock, which can read only the paths the project or package declares and has no
network. The result must be a serializable value; it comes back serialized and is embedded in read-only memory, shared
by every core. Packages that need to generate code at install time do it this way (section 11.3).

## User stories

### Story 1: a table computed at build time (P1)

As a developer, I want `const table = comptime(() => buildTable())` to cost nothing at run time.

Independent test: a 64 KiB lookup table built by `comptime`; the executable contains it in `.rodata` and the function
`buildTable` is absent from the executable.

Acceptance scenarios:

1. Given `const primes = comptime(() => sieve(10_000))`, when built, then `primes` is a read-only array and `sieve` is
   not in the executable.
2. Given a `comptime` function that reads `content/posts/*.md` declared in `[comptime] read = ["content/**"]`, when
   built, then it reads them; reading `/etc/passwd` fails with `comptime::denied-read`.

### Story 2: confined and reproducible (P1)

As someone who builds third-party packages, I want `comptime` code unable to reach the network or files it did not
declare, so that a build cannot exfiltrate data.

Acceptance scenarios:

1. Given a `comptime` function that calls `fetch`, when built, then it fails with `comptime::denied-network`.
2. Given a `comptime` function that loops forever, when built, then it is stopped after `comptime.timeout` (default
   30 s) with `comptime::timeout`.

## Requirements

### Functional requirements

- **FR-001**: `comptime(f)` accepts a closure with no captured variables other than module-level immutable bindings and
  other `comptime` results; anything else is `comptime::capture`.
- **FR-002**: The result type must be serializable (`contracts/serializable.md`); otherwise `comptime::not-serializable`
  naming the offending field type.
- **FR-003**: The compiler compiles the transitive closure of `f` with Cranelift for the host, and a child process of the
  compiler loads the objects in memory with the runtime it already has and runs them (D-064). Of the statements of a
  module of the program run only the declarations that `f` reaches: that of each variable it reads, of each class it uses
  and what these need in turn. Any other statement, such as a call that fills a map after its declaration, does not run.
  A variable whose declaration uses `await` has no value there: `comptime::capture`.
- **FR-004**: The worker runs as a child process with: Landlock read access only to the declared paths (project
  `[comptime] read`, package `rt.toml` `[comptime] read` relative to the package root) and to the toolchain's `std/`; no
  write access; a seccomp filter that denies network system calls and process creation; `RLIMIT_AS` of
  `comptime.memory` (default 2 GiB); a wall-clock timeout `comptime.timeout`.
  When the kernel has no Landlock ABI or no seccomp, the build fails with `comptime::sandbox-unavailable`; there is
  no unconfined mode.
- **FR-005**: Inside a worker, `rt:fs` read functions and `rt:text`, `rt:json`, `rt:collections`, `rt:encoding`,
  `rt:crypto` hashing, `rt:time` formatting with a fixed clock (`SOURCE_DATE_EPOCH`) and `Math.random` with a fixed seed
  are available; `fetch`, `rt:net`, `rt:http` client, `rt:sql`, write functions of `rt:fs` and `Date.now` of the real
  clock throw `comptime::denied-*` errors.
- **FR-006**: The result is written by the type of each of its objects as a constant of the IR, and embedded as read-only
  data with immortal headers (011 FR-010), with strings precomputed (004 FR-015). The tables of its collections use the
  secret of hashes that every process knows (010 `contracts/api-rt-abi-hashes.md`). The type of the result is read-only
  in every part: `readonly` properties, arrays and tuples, `ReadonlyMap` and `ReadonlySet`. A result with an object that its
  methods may write (one of a class, a `Date`, a `Uint8Array` or a collection of `rt:collections`) keeps its type, and each
  evaluation of the call gives a copy of the constant in the heap (JD-082).
- **FR-007**: The functions reachable only from `comptime` closures are removed from the executable (008 FR-010).
- **FR-008**: Errors thrown in `comptime` become build errors with the `comptime::threw` code, the error message and
  the TypeScript stack.
- **FR-009**: `comptime` results are cached by the hash of the compiled closure and of the content of every file it
  read; a change of a read file reruns it.
- **FR-010**: Static pages (043) and route tables use `comptime` internally with the same confinement.

### Success criteria

- **SC-001**: Every denial (network, write, undeclared read, process creation, timeout, memory) has a test that fails
  with its code.
- **SC-002**: A `comptime` call whose inputs did not change costs under 1 ms in a rebuild (cache hit).
- **SC-003**: The executable of story 1 contains the table and not the function (checked by symbol listing).

## Edge cases

- Nested `comptime` inside a `comptime` closure: evaluated in the same worker.
- A `comptime` closure that returns an object of a class with methods: the data is serialized; methods come from the class
  code, which stays in the executable when used at run time.
