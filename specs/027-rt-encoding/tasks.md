# Tasks: 027 `rt:encoding`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: copied and imported code (D-046)

- [x] T001 `crates/rt-encoding-core` copied from `viuzi-encoding` (FR-002)

## Phase 2: tests first
- [ ] T002 [US1] `std/encoding/tests/`: test vectors and corpora fetched and wired: RFC 4648, RFC 4180, msgpack test suite, protobuf conformance subset; fail first (FR-001, SC-001)

## Phase 3: the module
- [ ] T003 [US1] `std/encoding/`: `base64.encode`, `base64.decode`, `base32.encode`, `base32.decode`, `hex.encode`, `hex.decode`, `url.encodeComponent`, `url.decodeComponent`, `url.encodeForm`, `url.decodeForm`, `csv.parse`, `csv.stringify`, `csv.reader`, `csv.writer` (FR-001, FR-002, FR-003, FR-006)
- [ ] T004 [US1] `std/encoding/`: `msgpack.encode`, `msgpack.decode`, `protobuf.schema`, `protobuf.encode`, `protobuf.decode`, `utf16.encode`, `utf16.decode` (FR-001, FR-004, FR-005)
- [x] T005 `crates/rt-std-encoding/`: SIMD base64, base32 and hex with run-time dispatch in `src/arch/` (FR-002)
- [ ] T006 `crates/rtc-comptime/src/proto.rs`: proto3 parsing at build time (FR-005)
- [ ] T007 [US2] `std/encoding/msgpack.ts`: generated MessagePack codecs (FR-004)

## Fuzzing (D-054)

- [ ] T008 `fuzz/targets/base64.rs`, `base32.rs`, `hex.rs`, `csv.rs`, `msgpack.rs`, `protobuf.rs`, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)
## Phase 4: closing
- [ ] T009 `docs/tracking.md`: streaming memory and throughput measurements (SC-002, SC-003)
- [ ] T010 coverage of `std/encoding/` at 95 % (SC-001)

