# Tasks: 024 `rt:bytes`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [x] T001 [US1] `crates/rtc-tests/std/bytes/`: every symbol with boundary and error cases, no-copy checks by the memory of the core, which a copy a round would use up; fail first (FR-001, FR-002)

## Phase 2: the module
- [x] T002 [US1] `std/bytes/`: `Bytes`, `Bytes.from`, `Bytes.view`, `Bytes.concat`, `Bytes.empty`, `Bytes.prototype.length`, `Bytes.prototype.at`, `Bytes.prototype.slice`, `Bytes.prototype.equals`, `Bytes.prototype.compare`, `Bytes.prototype.indexOf`, `Bytes.prototype.startsWith`, `Bytes.prototype.endsWith`, `Bytes.prototype.split` (FR-001, FR-002)
- [x] T003 [US1] `std/bytes/`: `Bytes.prototype.toUint8Array`, `Bytes.prototype.asUint8Array`, `Bytes.prototype.toText`, `Bytes.prototype.toHex`, `Bytes.prototype.toBase64`, `BytesMut`, `BytesMut.prototype.length`, `BytesMut.prototype.capacity`, `BytesMut.prototype.push`, `BytesMut.prototype.append`, `BytesMut.prototype.reserve`, `BytesMut.prototype.clear`, `BytesMut.prototype.truncate`, `BytesMut.prototype.set` (FR-001)
- [x] T004 [US1] `std/bytes/`: `BytesMut.prototype.freeze`, `BytesMut.prototype.splitTo`, `Reader`, `Reader.prototype.remaining`, `Reader.prototype.position`, `Reader.prototype.u8`, `Reader.prototype.i8`, `Reader.prototype.u16le`, `Reader.prototype.u16be`, `Reader.prototype.i16le`, `Reader.prototype.i16be`, `Reader.prototype.u32le`, `Reader.prototype.u32be`, `Reader.prototype.i32le` (FR-001, FR-002, FR-004)
- [x] T005 [US1] `std/bytes/`: `Reader.prototype.i32be`, `Reader.prototype.u64le`, `Reader.prototype.u64be`, `Reader.prototype.i64le`, `Reader.prototype.i64be`, `Reader.prototype.f32le`, `Reader.prototype.f32be`, `Reader.prototype.f64le`, `Reader.prototype.f64be`, `Reader.prototype.varU64`, `Reader.prototype.varI64`, `Reader.prototype.bytes`, `Reader.prototype.text`, `Reader.prototype.skip` (FR-001, FR-004)
- [x] T006 [US1] `std/bytes/`: `Writer`, `Writer.prototype.u8`, `Writer.prototype.i8`, `Writer.prototype.u16le`, `Writer.prototype.u16be`, `Writer.prototype.i16le`, `Writer.prototype.i16be`, `Writer.prototype.u32le`, `Writer.prototype.u32be`, `Writer.prototype.i32le`, `Writer.prototype.i32be`, `Writer.prototype.u64le`, `Writer.prototype.u64be`, `Writer.prototype.i64le` (FR-001)
- [x] T007 [US1] `std/bytes/`: `Writer.prototype.i64be`, `Writer.prototype.f32le`, `Writer.prototype.f32be`, `Writer.prototype.f64le`, `Writer.prototype.f64be`, `Writer.prototype.varU64`, `Writer.prototype.varI64`, `Writer.prototype.bytes`, `Writer.prototype.text`, `Writer.prototype.length`, `Writer.prototype.finish`, `constantTimeEquals` (FR-001, FR-005)
- [ ] T008 `crates/rt-std-bytes/tests/shared.rs`: a buffer received from a socket and a file is shared with no copy and released when its last `Bytes` dies, under the collector and in an arena; fail first; then `crates/rt-std-bytes/src/shared.rs` (FR-003)
- [x] T009 `crates/rtc-tests/std/bytes/view-guard.ts` first, then `crates/rtc-lower/src/shared_bytes.rs` and `std/lang/array_buffer.ts`: development write-guard of `Bytes.view` (FR-002)

## Fuzzing (D-054)

- [ ] T010 `fuzz/targets/reader.rs`: every read method on arbitrary buffers, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)
## Phase 3: closing
- [ ] T011 `docs/tracking.md`: bandwidth benchmark and constant-time statistics (SC-002, SC-003)
- [ ] T012 coverage of `std/bytes/` at 95 % (SC-001)

