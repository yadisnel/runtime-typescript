# Specification 021: Web standards

**Branch**: `021-web-standards` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: design
document figure 1 and figure 11 (web standards: `fetch`, `Request`/`Response`, `URL`, streams, `TextEncoder`,
`crypto.subtle`) and section 12.2 (web standards first); decisions D-049, D-018.

## Summary

Where a standard web API exists, rt implements it instead of inventing another (principle V). This specification
covers `fetch`, `Request`, `Response`, `Headers`, `URL`, `URLSearchParams`, `URLPattern`, the WHATWG streams with the
compression and text streams, `TextEncoder` and `TextDecoder`, `atob` and `btoa`, `EventTarget` with `Event` and
`CustomEvent`, `AbortController` and `AbortSignal`, `Blob`, `File`, `FormData`, Web Crypto and `performance`. Behaviour
follows the WHATWG and W3C standards, measured with the Web Platform Tests filtered to these interfaces. The classes are
written in strict TypeScript over native pieces in `crates/rt-std-web` (URL parsing, encodings, Web Crypto through
`rt-crypto` from TeselaDB). Server requests and responses are views over the engine's buffers: a request body is read from the socket as
a stream, and a response body is written to the socket as it is produced.

## User stories

### Story 1: the web APIs I know (P1)

As a developer who knows `fetch` and `Response`, I want the same classes with the same behaviour, so that handler code
reads like Deno, Bun or Workers code.

Independent test: the selected Web Platform Tests pass for every interface of the contracts.

Acceptance scenarios:

1. Given `new URL("../a?b=1#c", "https://x.test/p/q")`, when read, then `href` is `https://x.test/a?b=1#c`, as the
   standard requires.
2. Given `await fetch("https://example.test/data.json")` against a local TLS test server, when awaited, then the
   response has the status, headers and body of the server, and `AbortSignal.timeout(10)` cancels a slow one with an
   `AbortError`.

### Story 2: streaming without buffering (P1)

As someone who serves large bodies, I want request and response bodies streamed, so that memory per request stays small.

Independent test: upload 1 GiB through a handler that pipes `req.body` through `CompressionStream("gzip")` into a file;
resident memory stays under 16 MiB above idle.

Acceptance scenarios:

1. Given `new Response(stream)` where the stream produces chunks every 100 ms, when served, then each chunk reaches the
   client as it is produced (HTTP/1.1 chunked or HTTP/2 DATA frames).

### Story 3: Web Crypto that interoperates (P2)

As a developer, I want `crypto.subtle` to produce and verify what browsers and other runtimes produce and verify.

Independent test: Wycheproof vectors for each algorithm, and keys exported by the reference engine imported in rt and
the reverse.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of the contracts of this specification exists with its signature and the behaviour of its
  standard; the conformance suite is the Web Platform Tests at a pinned commit, filtered to these interfaces and to the
  strict subset, with the selection in `crates/rt-std-web/wpt/selection.tsv`.
- **FR-002**: `fetch` follows the Fetch standard for clients on top of 034: redirect modes, `AbortSignal`, streaming
  request and response bodies, `keepalive` ignored, no CORS (server-side runtime), cookies only through an explicit jar, and the outbound destination policy of 034 against SSRF.
- **FR-003**: `Request`, `Response` and `Headers` follow the Fetch standard, extend the M0 subset of 014 without
  changing it, and in the server wrap the engine's request and reply without copying headers or body.
- **FR-004**: `URL`, `URLSearchParams` and `URLPattern` follow the WHATWG URL and URL Pattern standards; IDNA processing
  uses UTS 46 tables generated into the crate; literal `URLPattern`s compile at build time.
- **FR-005**: Streams follow the WHATWG Streams standard, including BYOB readers, backpressure through
  `desiredSize`, `pipeTo`, `pipeThrough`, `tee`, `ReadableStream.from` and async iteration; socket and file streams are
  byte streams backed by the engine.
- **FR-006**: `TextEncoder`, `TextDecoder`, `TextEncoderStream`, `TextDecoderStream`, `atob` and `btoa` follow the
  WHATWG Encoding standard and HTML; decoding supports every encoding of the Encoding standard.
- **FR-007**: `EventTarget`, `Event`, `CustomEvent`, `DOMException`, `AbortController` and `AbortSignal` follow the DOM
  standard for event targets without a tree (no capture or bubble phases).
- **FR-008**: `Blob`, `File` and `FormData` follow the File API and XHR standards; multipart parsing streams file parts
  and enforces the body limit (D-035).
- **FR-009**: Web Crypto follows the W3C Web Cryptography API with the algorithms listed for `crypto.subtle`, through
  `rt-crypto` (D-049); `crypto.getRandomValues` and `crypto.randomUUID` use `getrandom(2)` with a per-core buffer.
- **FR-010**: `performance` follows High Resolution Time and User Timing for `mark` and `measure`, per core.
- **FR-011**: `CompressionStream` and `DecompressionStream` support `gzip`, `deflate`, `deflate-raw` and, as an rt
  extension listed in `docs/js-divergences.md`, `brotli`.
- **FR-012**: Every class is usable from island code (043) with the browser's native implementation; the compiler maps
  the import to the browser global.

### Success criteria

- **SC-001**: 100 % of the selected Web Platform Tests pass on both targets in development and release builds.
- **SC-002**: The 1 GiB streamed upload of story 2 stays under 16 MiB of extra resident memory.
- **SC-003**: Every Wycheproof vector of the supported algorithms passes, and keys and signatures interoperate with the
  reference engine both ways.
- **SC-004**: Parsing a URL costs under 300 ns for a 60-byte ASCII URL on x86_64 at 3 GHz.

## Edge cases

- A `Response` constructed with a body that is a stream from another request: piped without buffering.
- `Request.signal` on the server: aborted when the client closes the connection or the request time limit hits.
- `TextDecoder` with `fatal: true` on invalid input: `TypeError` with code `ERR_ENCODING_INVALID_DATA`.
