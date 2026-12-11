# Implementation plan: 045 Assets

**Branch**: `045-assets` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

An asset pipeline in the compiler (`rtc-assets`) and a serving layer in the runtime (`rt-std-assets`).

## Technical context

- Languages: Rust and rt TypeScript; `rt-image`, `rt-avif`, `rt-font`, `rt-brotli` (D-051).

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
crates/rtc-assets/src/{image.rs, css/, font.rs, hash.rs, pipeline.rs}
crates/rt-std-assets/src/{serve.rs, embedded.rs}
std/ui/assets.ts
crates/rt-image/
crates/rt-avif/
crates/rt-font/
fuzz/targets/{png.rs, jpeg.rs, webp.rs, gif.rs, svg.rs, css.rs, font.rs}
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
