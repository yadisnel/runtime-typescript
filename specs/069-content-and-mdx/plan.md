# Implementation plan: 069 Content collections and MDX

**Branch**: `069-content-and-mdx` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

A Markdown and MDX compiler that emits JSX into the normal pipeline.

## Technical context

- Language: Rust (parsers), rt TypeScript (API).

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
std/content/{mod.ts, collection.ts}
crates/rtc-content/src/{markdown.rs, mdx.rs, highlight.rs}
fuzz/targets/{markdown.rs, mdx.rs, frontmatter.rs}
```

## Performance budget

SC-002.

## Complexity tracking

None.
