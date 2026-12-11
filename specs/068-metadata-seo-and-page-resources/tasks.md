# Tasks: 068 Metadata, SEO and page resources

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: copied and imported code (D-046)

- [ ] T001 `crates/rt-raster`: import `resvg`, `usvg` and `tiny-skia` with their tests first (FR-005)
## Phase 2: tests first
- [ ] T002 [US1] Lighthouse and sitemap validation on `examples/fullstack`; fail first (FR-002, FR-004, SC-001)
- [ ] T003 [US2] `std/ui/tests/`: social image rendering tests with Latin, Arabic and CJK titles; fail first (FR-005, SC-002)
- [ ] T004 [US3] `std/ui/tests/`: Early Hints trace test; fail first (FR-008)

## Phase 3: metadata and resources
- [ ] T005 [US1] `std/ui/metadata.ts`, `crates/rt-std-og` and `crates/rt-cli/src/cmd/font.rs`: `metadata`, `generateMetadata`, `jsonLd`, `sitemap.ts`, `robots.ts`, `manifest.ts`, `icon files`, `opengraph-image.tsx`, `ImageResponse`, `Script`, `Early Hints`, `rt font add`, `service worker` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-007, FR-008, FR-009, FR-010)
- [ ] T006 `std/ui/metadata.ts`: metadata merge and streaming into the head (FR-002, FR-003)
- [ ] T007 `crates/rt-std-og/`: layout subset, shaping with `rt-font`, rasterization with `rt-raster` (FR-005)
- [ ] T008 `jsonLd` escaping (FR-006)
- [ ] T009 `Script` strategies with nonce and SRI (FR-007)
- [ ] T010 license check in `rt font add` (FR-009)
- [ ] T011 `std/ui/client/sw.ts`: service worker generation rules (FR-010)

## Phase 4: closing
- [ ] T012 `docs/tracking.md`: coverage at 95 % (SC-003)

