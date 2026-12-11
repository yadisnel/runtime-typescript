# Tasks: 014 Prototype, the fetch handler

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, the handler (P1)

- [ ] T001 [US1] `e2e/tests/m0_hello.rs` and `examples/hello/`: build, run, `GET /`, `GET /json`, 404, 413; fail first (FR-001, FR-002, SC-001)
- [ ] T002 [US1] `std/web/request.ts`, `response.ts`, `headers.ts`, `url.ts` with tests: `Request.prototype.method`, `Request.prototype.url`, `Request.prototype.headers`, `Request.prototype.text`, `Request.prototype.json`, `Response`, `Response.json`, `Response.prototype.status`, `Headers.prototype.get`, `Headers.prototype.set`, `Headers.prototype.has`, `URL.prototype.pathname`, `URL.prototype.search`, `URLSearchParams.prototype.get` (FR-003)
- [ ] T003 [US1] generated JSON serializer for `Response.json` with output equal to `JSON.stringify` (FR-004)
- [ ] T004 [US1] `crates/rt-std-http/src/fetch_bridge.rs`: engine HTTP/1.1 server to `fetch`, keep-alive, pipelining, port (FR-002, FR-001)
- [ ] T005 [US1] `crates/rt-std-http/src/fetch_bridge.rs`: arena per request (FR-005)
- [ ] T006 [US1] `rt build` and `rt run` of the M0 subset of 040 (FR-006)

## Phase 2: story 2, performance (P1)

- [ ] T007 [US2] `bench/scenarios/m0/`: rt and Node 24 versions of the handler, `wrk` runs, three rounds (SC-002)
- [ ] T008 [US2] `e2e/tests/m0_hello.rs`: zero heap allocations per plaintext request after warm-up (SC-003)
## Phase 3: closing

- [ ] T009 coverage of `crates/rt-std-http/src/fetch_bridge.rs` and the M0 part of `std/web/` at 95 % of lines, functions and branches (SC-001)
