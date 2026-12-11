# Implementation plan: 014 Prototype, the fetch handler

**Branch**: `014-prototype-fetch-handler` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Integration work: `examples/hello`, the M0 web types in `std/web/` backed by `rt-std-web`, the bridge from the engine's
HTTP/1.1 server to the `fetch` handler in `rt-std-http`, and the `m0` benchmark scenario. The checker, lowering and
back end only need the M0 rows of 003.

## Technical context

- Languages: Rust and rt TypeScript.
- Testing: e2e on both targets, the benchmark scenario against Node 24.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | The example is valid TypeScript |
| II. One core | Complies | Requests stay on their core |
| III. One compiler | Complies | Cranelift only in M0 |
| IV. Linux | Complies | Both targets |
| V. Batteries | Complies | Standard web types |
| VI. Secure | Complies | Body limit |
| VII. Verification first | Complies | e2e first |
| VIII. Performance | Complies | SC-002 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
examples/hello/{rt.toml, src/main.ts, tests/hello.test.ts}
std/web/{request.ts, response.ts, headers.ts, url.ts}
crates/rt-std-web/   crates/rt-std-http/src/fetch_bridge.rs
bench/scenarios/m0/
```

## Performance budget

SC-002 and SC-003.

## Complexity tracking

None.
