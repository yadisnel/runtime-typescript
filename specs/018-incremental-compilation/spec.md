# Specification 018: Incremental compilation and cache

**Branch**: `018-incremental-compilation` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**:
design document section 4.2, section 6.6, chapter 14 (development cycle under 300 ms); decisions D-014.

## Summary

Every module is compiled separately to IR and machine code and stored in a cache keyed by a hash of its content, its
dependencies' interfaces and the compiler options. Registry packages are compiled once per version and target, like
Rust crates. In development only what changed is recompiled and the link is incremental; in release the whole program
is optimized together (052). This specification defines the cache keys, the cache layout on disk, the invalidation
rules, the shared IR cache of the registry and the measurements that keep the save-to-reload cycle under 300 ms.

## User stories

### Story 1: change one file, rebuild one module (P1)

As a developer, I want a body change in one file to rebuild only that module, so that `rt dev` reloads fast.

Independent test: `examples/modules-200`; change a function body; only that module is recompiled (cache statistics)
and the cycle from save to listening is under 300 ms.

Acceptance scenarios:

1. Given a change inside a function body, when rebuilt, then the importers are not rechecked or recompiled,
   except those with the code of that function inlined, which are recompiled.
2. Given a change of an exported signature, when rebuilt, then the direct importers are rechecked, and only those whose
   typed IR changed are recompiled.

### Story 2: packages compiled once (P2)

As a developer, I want a dependency compiled once per version and target, so that a new project does not recompile
the world.

Acceptance scenarios:

1. Given `fechas = "^2.1"` resolved to 2.1.4, when two projects build, then the second takes its IR from the cache.

## Requirements

### Functional requirements

- **FR-001**: The cache stores, per module: parse result summary, check summary (007 FR-009), typed IR, analysis
  facts that are module-local, lowered IR, and object code per back end and target.
- **FR-002**: Keys are BLAKE3 hashes of: the toolchain version, the size and the time of its program, and the ABI version; the module bytes; the interface hashes
  of its direct imports; the compiler options that affect the stage (mode, target, CPU level, features).
- **FR-003**: Whole-program facts of 008 (monomorphization sets, escape summaries, devirtualization) are recomputed on
  every build from cached per-module summaries; their result for a module is part of that module's codegen key, so a
  change elsewhere that changes those facts recompiles the module.
- **FR-004**: The project cache lives in `.rt/cache/` of the project; the user cache in `$XDG_CACHE_HOME/rt/` (default
  `~/.cache/rt/`) holds the standard library and dependency artefacts shared across projects.
- **FR-005**: The cache is safe under concurrent builds: entries are written to a temporary file and renamed; a lock
  file per project serializes link steps only.
- **FR-006**: `rt clean` removes `.rt/cache/`; `rt clean --global` removes the user cache; the user cache is trimmed to
  `build.cache_size` (default 10 GiB) by least recent use at the end of a build that adds to it.
- **FR-007**: The registry (061) stores the cached IR of each package version per target; `rt` downloads it when the
  content hash matches the published source, and otherwise compiles locally.
- **FR-008**: `rt build --timings` prints the time of each stage, the link among them, and of each module, and the cache hit rate.
- **FR-009**: A corrupted cache entry (bad checksum) is deleted and rebuilt with a warning, never used.
- **FR-010**: A build without diagnostics leaves the record of what it asked the file system and what it was told: the
  bytes of each file, the names in each folder it listed, where each path led, and what was not there. The next build
  with the same manifest and options asks the same again. When every answer is the same, and the files of the toolchain
  and of `dist/` are as the build left them, it does nothing else.

### Success criteria

- **SC-001**: Save-to-listening under 300 ms on `examples/modules-200` for a body change, on 8 host cores, measured by
  057's `dev-cycle` scenario.
- **SC-002**: A no-change rebuild of `examples/fullstack` under 100 ms.
- **SC-003**: The cache corruption tests (truncated entry, wrong hash, concurrent writers) all pass.

## Edge cases

- The toolchain upgraded: every key changes; the old entries are trimmed by size.
- Clock skew or file timestamps in the future: keys use content hashes only; timestamps are never trusted.
