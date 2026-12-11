# Implementation plan: 021 Web standards

**Branch**: `021-web-standards` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Write each interface in strict TypeScript under `std/web/` and its native pieces in `crates/rt-std-web` (URL parser, encodings, Web Crypto, compression). Conformance comes from the Web Platform Tests; streaming from the engine's buffers.

## Technical context

- Languages: rt TypeScript and Rust.
- Dependencies: `rt-crypto`, `rt-brotli`, `rt-deflate` (D-046, D-049, D-051).
- Testing: Web Platform Tests selection, Wycheproof vectors, streaming memory tests.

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
std/web/{fetch.ts, request.ts, response.ts, headers.ts, url.ts, streams.ts, encoding.ts, events.ts, abort.ts, blob.ts,
         formdata.ts, crypto.ts, performance.ts}
crates/rt-std-web/src/{url.rs, idna.rs, encoding.rs, subtle.rs, compress.rs, multipart.rs}
crates/rt-std-web/wpt/selection.tsv
crates/rt-deflate/
crates/rt-brotli/
fuzz/targets/{url.rs, multipart.rs, text_decoder.rs, formdata.rs}
```

## Performance budget

SC-002 and SC-004.

## Complexity tracking

None.
