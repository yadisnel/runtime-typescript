# Tasks: 043 Islands and static pages

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `crates/rtc-client/tests/`: headless-browser hydration and load-strategy tests; fail first (FR-005, FR-006)
- [ ] T002 [US2] `crates/rtc-client/tests/`: static route tests from memory with compression; fail first (FR-008)
- [ ] T003 [US3] `crates/rtc-client/tests/`: revalidation test; fail first (FR-009)

## Phase 2: islands and static pages
- [ ] T004 [US1] `std/ui/island.ts`, `std/ui/client/` and `crates/rtc-client`: `island`, `claim`, `useAction`, `useQuery`, `useStream`, `navigate`, `prerender`, `revalidate`, `paths` (FR-001, FR-004, FR-005, FR-006, FR-008, FR-009, FR-010)
- [ ] T005 `crates/rtc-client/src/emit.rs`: IR to ES2022 with SWC printing and minification; `swc_ecma_visit`, `swc_ecma_minifier` and the transforms it uses imported into `crates/rtc-swc` first, their output equal to the original's on SWC's minifier fixtures, and the `import()` calls of island code added to the imports of `rtc-syntax` with them (D-059) (FR-002)
- [ ] T006 `std/ui/client/`: runtime under 6 KiB (FR-003)
- [ ] T007 props serializer generation and `ui::island-props` (FR-004)
- [ ] T008 `crates/rtc-resolve/src/graph.rs`: server-in-client checks with 044 (FR-007)
- [ ] T009 `paths` for dynamic static routes (FR-010)

## Phase 3: closing
- [ ] T010 `docs/tracking.md`: JavaScript size and static latency measurements (SC-002, SC-003)
- [ ] T011 `docs/tracking.md`: coverage at 95 % (SC-001)
