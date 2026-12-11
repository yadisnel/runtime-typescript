# Implementation plan: 068 Metadata, SEO and page resources

**Branch**: `068-metadata-seo-and-page-resources` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Typed metadata in `rt:ui`, file conventions in the router generator, an image renderer in Rust.

## Technical context

- Languages: rt TypeScript and Rust; `rt-raster` and `rt-font` (D-043, D-051).

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Every symbol has a static type |
| II. One core | Complies | State per core; nothing shared mutable |
| III. One compiler | Complies | Tests run in development and release builds |
| IV. Linux | Complies | Both targets |
| V. Batteries | Complies | Module of the standard library |
| VI. Secure | Complies | Inputs validated; errors with stable codes |
| VII. Verification first | Complies | Tests of each symbol before it |
| VIII. Performance | Complies | Budget below |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies |  |

## Structure

```text
std/ui/metadata.ts
crates/rt-std-og/src/{layout.rs, text.rs, raster.rs}
crates/rt-cli/src/cmd/font.rs
std/ui/client/sw.ts
crates/rt-raster/
```

## Performance budget

SC-002.

## Complexity tracking

None.
