# Tasks: 045 Assets

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: copied and imported code (D-046)

- [ ] T001 `crates/rt-image` (imported `zune-jpeg`, `image-webp`, scaling from `viuzi-images`), `crates/rt-avif` (imported `rav1e`, `ravif`, no assembly), `crates/rt-font` (imported `subsetter`, `ttf-parser`, `rustybuzz`), each with its tests first; the asset variants use `rt-deflate` and `rt-brotli` of 021 and `rt-compress` of 033 (FR-003, FR-006, FR-007)

## Phase 2: tests first
- [ ] T002 [US1] image import and `Image` output tests, layout-shift check; fail first (FR-003)
- [ ] T003 [US2] `crates/rtc-assets/tests/`: critical CSS tests per route; fail first (FR-005)
- [ ] T004 [US3] `crates/rtc-assets/tests/`: embed modes and CDN manifest tests; fail first (FR-008, FR-010)

## Phase 3: the pipeline
- [ ] T005 [US1] `crates/rt-std-assets`, `crates/rtc-assets` and `std/ui/assets.ts`: `asset imports`, `css modules`, `global css`, `font imports`, `Image`, `Font`, `asset`, `/_a/` (FR-001, FR-002, FR-003, FR-004, FR-006, FR-007)
- [ ] T006 `crates/rtc-assets/src/image.rs`: decode, resize, AVIF and WebP encode, blur placeholders, cache (FR-003)
- [ ] T007 `crates/rtc-assets/src/css/`: tokenizer, parser, scoping, minifier, `asset::css-class` (FR-004)
- [ ] T008 `crates/rtc-assets/src/css/`: critical CSS extraction from component output (FR-005)
- [ ] T009 `crates/rtc-assets/src/font.rs`: subsetting and WOFF2 (FR-006)
- [ ] T010 hash naming and `.rt_assets` with compressed variants (FR-007, FR-008)
- [ ] T011 per-core `sendfile` handles and cache headers in `crates/rt-std-assets` (FR-009)
- [ ] T012 `crates/rtc-assets/src/pipeline.rs`: parallel processing (FR-011)
- [ ] T013 `crates/rt-std-assets/src/serve.rs`: development serving from disk (FR-012)

## Fuzzing (D-054)

- [ ] T014 `fuzz/targets/png.rs`, `jpeg.rs`, `webp.rs`, `gif.rs`, `svg.rs`, `css.rs`, `font.rs`, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)
## Phase 4: closing
- [ ] T015 `docs/tracking.md`: Lighthouse and rebuild cache measurements (SC-002, SC-003)
- [ ] T016 coverage of `rtc-assets` and `rt-std-assets` at 95 % (SC-001)

