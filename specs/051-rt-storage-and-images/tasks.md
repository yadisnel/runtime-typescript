# Tasks: 051 `rt:storage` and image transforms

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/storage/tests/`: MinIO fixture with presigned uploads; fail first (FR-002, FR-003)
- [ ] T002 [US2] `std/storage/tests/`: image route tests with format negotiation, caching, and remote sources at private addresses refused; fail first (FR-005)

## Phase 2: the module
- [ ] T003 [US1] `std/storage/` and `crates/rt-std-storage`: `storage.s3`, `storage.local`, `Bucket.prototype.put`, `Bucket.prototype.get`, `Bucket.prototype.head`, `Bucket.prototype.delete`, `Bucket.prototype.deleteMany`, `Bucket.prototype.list`, `Bucket.prototype.copy`, `Bucket.prototype.presignGet`, `Bucket.prototype.presignPut`, `Bucket.prototype.presignPost`, `image.transform`, `image.probe` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006)
- [ ] T004 [US1] `std/storage/` and `crates/rt-std-storage`: `imageRoute` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006)
- [x] T005 SigV4 signing and multipart uploads in `crates/rt-std-storage/src/s3.rs` (FR-002)
- [ ] T006 `std/storage/image.ts`: pixel limit and blocking-pool transforms (FR-004)
- [ ] T007 `std/storage/local.ts`: local driver with signed URLs (FR-006)

The requests, the answers and the uploads in parts of T003 are in `crates/rt-std-storage`, without sockets: `s3.rs` builds
and signs each request, `answer.rs` reads what the server sends and `multipart.rs` says what to send next. T003 still needs
`std/storage/` with its HTTP client, and T001 a run against MinIO.

## Phase 3: closing
- [ ] T008 `docs/tracking.md`: throughput and latency measurements (SC-002, SC-003)
- [ ] T009 `docs/tracking.md`: coverage at 95 % (SC-001)
