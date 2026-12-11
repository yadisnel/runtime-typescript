# Tasks: 042 `rt:ui` and server rendering

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] streaming tests with timed `Suspense` blocks and out-of-order resolution; fail first (FR-004)
- [ ] T002 [US2] `std/ui/tests/`: XSS corpus with every escaping context; fail first (FR-003)
- [ ] T003 [US3] `examples/fullstack` page tests through route files; fail first (FR-006)

## Phase 2: the framework
- [ ] T004 [US1] `std/ui/` and `crates/rtc-lower/src/jsx_server.rs`: `signal`, `computed`, `effect`, `batch`, `untrack`, `onMount`, `onCleanup`, `store`, `resource`, `createContext`, `useContext`, `Suspense`, `ErrorBoundary`, `Show` (FR-001, FR-002, FR-004, FR-007, FR-008)
- [ ] T005 [US1] `std/ui/` and `crates/rtc-lower/src/jsx_server.rs`: `For`, `Switch`, `Match`, `Dynamic`, `Portal`, `Head`, `Title`, `Meta`, `Form`, `unsafeHTML`, `Layout`, `Page`, `loader`, `render` (FR-001, FR-002, FR-003, FR-005, FR-006, FR-007)
- [ ] T006 [US1] `std/ui/` and `crates/rtc-lower/src/jsx_server.rs`: `renderToString`, `JSX.IntrinsicElements` (FR-001, FR-002, FR-003)
- [ ] T007 `crates/rtc-lower/src/jsx_server.rs`: components to byte writes with precomputed parts (FR-002)
- [ ] T008 `crates/rtc-lower/src/jsx_server.rs`: context-aware escaping in the generated writers (FR-003)
- [ ] T009 `std/ui/server/stream.ts`: shell flushing, `Suspense` markers, swap script (FR-004)
- [ ] T010 `std/ui/head.ts`: head collection (FR-005)
- [ ] T011 route `loader` and page wiring with layouts and error pages (FR-006)
- [ ] T012 `std/ui/control.ts`: control-flow components lowered to branches (FR-007)
- [ ] T013 `ui::client-only` checks (FR-008)
- [ ] T014 `std/ui/tests/`: HTML5 well-formedness tests against the html5lib serializer expectations (FR-009)
- [ ] T015 `std/ui/server/stream.ts`: render error placement (FR-010)
- [ ] T016 `crates/rtc-lower/src/jsx_server.rs`: arena-only allocation check (FR-011)

## Phase 3: closing
- [ ] T017 `docs/tracking.md`: render benchmark against React 19 on Node 24 and shell latency (SC-002, SC-003)
- [ ] T018 coverage of `std/ui/` server code at 95 % (SC-001)
