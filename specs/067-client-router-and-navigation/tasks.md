# Tasks: 067 Client router and navigation

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/ui/client/tests/`: browser navigation and prefetch tests; fail first (FR-003, FR-004, SC-002)
- [ ] T002 [US2] `route::unknown-href` programs; fail first (FR-005)
- [ ] T003 [US3] `std/ui/client/tests/`: state-helper tests at several depths; fail first (FR-006, FR-007)
- [ ] T004 [US4] `std/ui/client/tests/`: intercepting route tests; fail first (FR-008)

## Phase 2: the router
- [ ] T005 [US1] `std/ui/client/router.ts`, `std/ui/link.tsx` and `crates/rtc-resolve/src/routes.rs`: `Link`, `TypedHref`, `href`, `useRouter`, `usePathname`, `useSearchParams`, `useParams`, `soft navigation`, `_loading.tsx`, `_not-found.tsx`, `_forbidden.tsx`, `_unauthorized.tsx`, `_global-error.tsx`, `_template.tsx` (FR-001, FR-003, FR-005, FR-006, FR-007, FR-008, FR-009)
- [ ] T006 [US1] `std/ui/client/router.ts`, `std/ui/link.tsx` and `crates/rtc-resolve/src/routes.rs`: `notFound`, `forbidden`, `unauthorized`, `parallel routes`, `intercepting routes`, `view transitions` (FR-001, FR-003, FR-005, FR-006, FR-007, FR-008, FR-009)
- [ ] T007 router size budget and the no-JavaScript `<a>` behaviour (FR-002, SC-003)
- [ ] T008 segment streaming on the server in `crates/rt-std-http/src/segments.rs` (FR-003)
- [ ] T009 `std/ui/client/router.ts`: view transitions and reduced motion (FR-009)
- [ ] T010 `std/ui/client/router.ts`: scroll restoration (FR-010)

## Phase 3: closing
- [ ] T011 `docs/tracking.md`: coverage at 95 % (SC-001)
