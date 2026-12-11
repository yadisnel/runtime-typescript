# Tasks: 066 Data cache and partial prerendering

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/cache/tests/`: multi-core and two-process invalidation tests; fail first (FR-003, FR-004, SC-003)
- [ ] T002 [US2] `std/cache/tests/`: partial prerender latency test; fail first (FR-006, SC-002)
- [ ] T003 [US3] `std/cache/tests/`: draft mode tests; fail first (FR-009)
- [ ] T004 [US4] `std/cache/tests/`: static export test; fail first (FR-010)

## Phase 2: the cache
- [ ] T005 [US1] `std/cache/data.ts`, `crates/rtc-lower/src/prerender.rs` and `crates/rt-cli/src/cmd/build_static.rs`: `cached`, `cachedComponent`, `cacheLife`, `cacheTag`, `revalidateTag`, `updateTag`, `revalidatePath`, `connection`, `[cache]`, `partial prerendering`, `draftMode`, `cache headers`, `rt build --static` (FR-001, FR-003, FR-004, FR-006, FR-009, FR-010)
- [ ] T006 `std/cache/data.ts`: per-core storage, keys, limits and eviction (FR-002)
- [ ] T007 `cache::request-data` check in `crates/rtc-types/src/cache_check.rs` (FR-005)
- [ ] T008 `std/cache/data.ts`: shell invalidation by contained tags (FR-007)
- [ ] T009 `crates/rtc-types/src/cache_check.rs`: cache headers and CDN purge webhook (FR-008)
- [ ] T010 `std/cache/data.ts`: metrics (FR-011)

## Phase 3: closing
- [ ] T011 `docs/tracking.md`: coverage at 95 % (SC-001)
