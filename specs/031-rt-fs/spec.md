# Specification 031: `rt:fs`

**Branch**: `031-rt-fs` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: design document section 5.6 (io_uring for disk) and the `rt:fs` row of 12.1.

## Summary

`rt:fs` reads and writes files asynchronously through the engine's file I/O, on io_uring (or linux-aio and the blocking
pool under epoll), so a core never waits for the disk. It covers whole-file helpers, atomic writes, directories,
metadata, links, permissions, temporary files that remove themselves, file watching with inotify, file handles with
positional I/O and streams, and POSIX path helpers. Errors carry the POSIX code name.

## User stories

### Story 1: files without blocking the core (P1)

As a developer, I want `await readText("data.json")` not to block other requests.

Independent test: a request reading a 100 MB file on a slow disk while short requests keep a p99 under 2 ms.

Acceptance scenarios:

1. Given a missing file, when `readFile` runs, then `FsError` has `code` `ENOENT`, `path` and `syscall` `openat`.

### Story 2: atomic writes (P1)

As a developer of a CLI or a cache, I want a write that is either complete or absent after a crash.

Independent test: a kill test during `writeFile(…, { atomic: true })` 1,000 times; the file is always the old or the new content.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-fs.md` exists with its behaviour.
- **FR-002**: File I/O runs on the engine's reactor: io_uring operations, or linux-aio for `O_DIRECT` handles, or the blocking pool under epoll; metadata calls without an io_uring opcode run on the blocking pool.
- **FR-003**: `writeFile` with `atomic` writes a temporary sibling, `fsync`s it, renames it and `fsync`s the directory.
- **FR-004**: `FsError` carries `code`, `path`, `syscall` and `errno`.
- **FR-005**: `watch` uses inotify with recursive watches added as directories appear.
- **FR-006**: `tempDir` and `tempFile` are disposable resources removed on `dispose` and at process exit.
- **FR-007**: `path` functions follow POSIX path semantics of the reference engine's `path.posix`.
- **FR-008**: Inside `comptime` only reads of declared paths are allowed (015).

### Success criteria

- **SC-001**: Every symbol has tests on io_uring and on epoll.
- **SC-002**: Reading a cached 1 GB file at least 4 GB/s.
- **SC-003**: Short-request p99 under 2 ms while another request reads 100 MB.

## Edge cases

- A path with a NUL byte: `TypeError` `ERR_INVALID_PATH`.
- `remove("/")`: refused with `ERR_FS_UNSAFE_REMOVE`.
