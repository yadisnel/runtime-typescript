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
std/web/{request.ts, response.ts, headers.ts, body.ts, url.ts, serve.ts, native.ts}
crates/rt-std-web/   crates/rt-std-http/src/{fetch_bridge.rs, message.rs, address.rs}
crates/rt-abi/src/request_entry.rs
crates/rtc-types/src/application.rs   crates/rtc-analysis/src/served.rs
bench/scenarios/m0/
```

## How a request reaches the program

1. When the default export of `src/main.ts` has a `fetch`, the checker adds the module `rt:application.ts`, which nobody
   writes. Its function `handle` gives that export to `serve` of `std/web/serve.ts`, whose parameter has the type of
   FR-001, so an export that does not fit is an ordinary type error at the export.
2. The program object names `handle` in `rt_program_handler` (012). `rt-start` calls `rt-std-http` with it once the
   modules of the core are initialized.
3. For each request `rt-std-http` begins an `Exchange` of `rt-abi`, enters an arena and calls `handle`. `serve.ts` makes
   the `Request` from the exchange, awaits `fetch` and leaves the status, the headers and the body of the `Response`
   there; an error leaves its stack instead.
4. The server writes the answer and ends the arena when the code of the request has ended.

When nothing but the server can reach the object with the `fetch`, the analysis knows that `serve.ts` calls that
function and no other, and what it makes is in the arena (008 `contracts/escape-rules.md`).

## Performance budget

SC-002 and SC-003.

## Complexity tracking

None.
