# Tasks: 069 Content collections and MDX

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/content/tests/`: blog example with a broken frontmatter fixture; CommonMark spec tests; fail first (FR-002, FR-003, SC-001)

## Phase 2: content
- [ ] T002 [US1] `std/content/` and `crates/rtc-content`: `defineCollection`, `Collection.prototype.all`, `Collection.prototype.get`, `Entry`, `markdown routes`, `markdown rendering`, `MdxComponents` (FR-001, FR-002, FR-003, FR-004, FR-005)
- [ ] T003 grammar import with `cargo xtask import`, the Oniguruma-to-`rt-regex` translation with a test per construct, then build-time rendering and colouring (FR-004)
- [ ] T004 `std/content/mod.ts`: metadata and sitemap integration (FR-005)

## Fuzzing (D-054)

- [ ] T005 `fuzz/targets/markdown.rs`, `mdx.rs`, `frontmatter.rs`, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)
## Phase 3: closing
- [ ] T006 `docs/tracking.md`: build speed and coverage (SC-002, SC-003)

