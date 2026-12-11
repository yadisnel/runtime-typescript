# Tasks: 035 `rt:ws` and `rt:sse`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/ws/tests/`: Autobahn suite harness for server and client in the Linux image; fail first (FR-002, SC-001)
- [ ] T002 [US1] `std/ws/tests/`: chat test with 4 cores and topics; fail first (FR-004)
- [ ] T003 [US2] SSE reconnection test with `EventSource`; fail first (FR-005)

## Phase 2: the modules
- [ ] T004 [US1] `std/ws/` and `crates/rt-std-http/src/ws.rs`: `ws.upgrade`, `ws.connect`, `ServerSocket`, `ServerSocket.prototype.send`, `ServerSocket.prototype.close`, `ServerSocket.prototype.ping`, `ServerSocket.prototype.bufferedAmount`, `ServerSocket.prototype.protocol`, `ServerSocket.prototype.data`, `ServerSocket.prototype.messages`, `ServerSocket.prototype.subscribe`, `ServerSocket.prototype.unsubscribe`, `ws.publish`, `ClientSocket` (FR-001, FR-002, FR-003, FR-004)
- [ ] T005 [US1] `std/ws/` and `crates/rt-std-http/src/ws.rs`: `ClientSocket.prototype.send`, `ClientSocket.prototype.close`, `ClientSocket.prototype.[Symbol.asyncIterator]`, `ClientSocket.prototype.protocol`, `WebSocket` (FR-001, FR-002, FR-006)
- [ ] T006 [US2] `std/sse/`: `sse`, `SseEvent`, `EventSource`, `sseClient` (FR-001, FR-005, FR-006)
- [ ] T007 `crates/rt-std-http/src/ws.rs`: backpressure and limits (FR-003)
- [ ] T008 `std/ws/server.ts`: error handling of handlers (FR-007)

## Fuzzing (D-054)

- [ ] T009 `fuzz/targets/ws_frames.rs`, `sse_stream.rs`, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)
## Phase 3: closing
- [ ] T010 `docs/tracking.md`: idle-socket memory and publish latency measurements (SC-002, SC-003)
- [ ] T011 `docs/tracking.md`: coverage at 95 % (SC-001)

