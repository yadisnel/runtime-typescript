# Implementation plan: 065 System tests and examples

**Branch**: `065-e2e-and-examples` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Example projects in `examples/` and black-box suites in `e2e/`, run in Docker.

## Technical context

- Languages: rt TypeScript (examples), Rust (suites), Playwright-free browser driving through the Chrome DevTools Protocol and WebDriver BiDi for Firefox, implemented in the suite crate.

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
examples/{hello, rest-api, fullstack, modules-200, techempower}/
e2e/{run.sh, compose.yaml, cli/, examples/, tests/, security/, editors/}
crates/xtask/src/e2e_coverage.rs
```

## Performance budget

SC-002.

## Complexity tracking

None.
