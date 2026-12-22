# Tasks: 031 `rt:fs`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/fs/tests/`: every symbol on io_uring and epoll in the Linux image; fail first (FR-001, FR-002)
- [ ] T002 [US2] `std/fs/tests/`: kill test of atomic writes (FR-003)

## Phase 2: the module
- [ ] T003 [US1] `std/fs/` and `crates/rt-std-fs`: `readFile`, `readText`, `readJson`, `writeFile`, `writeText`, `appendFile`, `exists`, `stat`, `lstat`, `readDir`, `mkdir`, `remove`, `rename`, `copy` (FR-001, FR-002, FR-003)
- [ ] T004 [US1] `std/fs/` and `crates/rt-std-fs`: `symlink`, `readLink`, `realPath`, `chmod`, `chown`, `utimes`, `tempDir`, `tempFile`, `watch`, `open`, `FileHandle`, `FileHandle.prototype.read`, `FileHandle.prototype.write`, `FileHandle.prototype.readAll` (FR-001, FR-002, FR-005, FR-006)
- [ ] T005 [US1] `std/fs/` and `crates/rt-std-fs`: `FileHandle.prototype.stat`, `FileHandle.prototype.truncate`, `FileHandle.prototype.sync`, `FileHandle.prototype.readable`, `FileHandle.prototype.writable`, `FileHandle.prototype.close`, `FileInfo`, `DirEntry`, `FsError`, `path.join`, `path.resolve`, `path.normalize`, `path.dirname`, `path.basename` (FR-001, FR-002, FR-004, FR-007)
- [ ] T006 [US1] `std/fs/` and `crates/rt-std-fs`: `path.extname`, `path.relative`, `path.isAbsolute`, `path.parse`, `path.format`, `path.sep`, `path.fromFileUrl`, `path.toFileUrl` (FR-001, FR-007)
- [ ] T007 `crates/rt-std-fs/src/ops.rs` on the engine's `file` and blocking pool (FR-002). Written, and its blocking part is tested; the test program `linux` of the crate, with every case on each backend, has yet to run on Linux
- [ ] T008 inotify watcher in `crates/rt-std-fs/src/watch.rs` (FR-005). Written, and its logic is tested; the cases `file`, `tree` and `flood` of the test program `linux` have yet to run on Linux
- [ ] T009 `crates/rt-std-fs/src/ops.rs`: comptime read checks wired with 015 (FR-008)

## Phase 3: closing
- [ ] T010 `docs/tracking.md`: throughput and latency measurements (SC-002, SC-003)
- [ ] T011 coverage of `std/fs/` and `rt-std-fs` at 95 % (SC-001)
