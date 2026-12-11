# Specification 014: Prototype, the fetch handler

**Branch**: `014-prototype-fetch-handler` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**:
design document section 6.3 and the M0 row of chapter 16.

## Summary

This specification closes milestone M0. Its exit criterion is the one of chapter 16: a handler that returns JSON
compiles to an executable and serves more requests per second than Node in the plaintext and JSON tests. The minimal
form of an application is an object with a `fetch` method, as in Deno, Bun or Cloudflare Workers, using the standard
`Request` and `Response` types. This specification wires the pieces of M0 together (parser, checker base, lowering,
Cranelift, linking, runtime, arenas) with a minimal HTTP/1.1 server and the subset of `Request`, `Response`,
`Response.json`, `URL` and `Headers` the handler needs, which 021 and 033 later complete without changing their
behaviour.

## User stories

### Story 1: the first handler runs (P1)

As a developer, I want the `fetch` handler of section 6.3 (without the SQL part) to compile and serve, so that rt does
something real from the first milestone.

Independent test: `examples/hello` with `GET /` returning `"Hello"` and `GET /json` returning `{ "message": "Hello" }`,
built with `rt build`, answered correctly by `curl`.

Acceptance scenarios:

1. Given `export default { async fetch(req: Request): Promise<Response> { … } }` in `src/main.ts`, when built and run,
   then `GET /json` answers 200 with `content-type: application/json` and the body.
2. Given an unknown path, when requested, then the handler's `new Response("Not found", { status: 404 })` is returned.

### Story 2: faster than Node (P1)

As the owner, I want the M0 executable to beat Node on plaintext and JSON on the same machine, as chapter 16 asks.

Independent test: `bench/` scenario `m0` with `wrk` on 16 cores against Node 24 running the same handler.

## Requirements

### Functional requirements

- **FR-001**: A module `src/main.ts` whose default export has a `fetch(req: Request): Promise<Response> | Response`
  method is an application; the runtime calls it for every request on the core that accepted the connection.
- **FR-002**: The M0 server implements HTTP/1.1 with keep-alive and pipelining on the engine's HTTP parser, on port
  `server.port` (default 3000, `PORT` overrides) of every core with `SO_REUSEPORT` (002).
- **FR-003**: The M0 subset of web types: `Request` (`method`, `url`, `headers`, `text()`, `json()`), `Response`
  (constructor with string body, `status`, `headers`; `Response.json(value, init)`), `Headers` (`get`, `set`, `has`),
  `URL` (`pathname`, `search`, `searchParams.get`), each with the semantics of the standard so that 021 extends them
  without change.
- **FR-004**: `Response.json` serializes with a serializer generated from the static type of its argument (the first
  piece of 026), with the same output as `JSON.stringify`.
- **FR-005**: Each request runs in its own arena (011), released after the response is written.
- **FR-006**: `rt build` and `rt run` of M0 (040's subset) build and run the example; `rt build` uses Cranelift.

### Success criteria

- **SC-001**: `examples/hello` answers correctly on both targets.
- **SC-002**: On 16 cores with `wrk -t16 -c256`, plaintext and JSON throughput above Node 24 running the same handler
  with its own HTTP server, on the same machine, three rounds; results in `bench/results/`.
- **SC-003**: Zero heap allocations per request after warm-up for the plaintext path, measured by the collector's
  counters.

## Edge cases

- A handler that throws in M0: 500 response and a log line (the full behaviour of 005 arrives in M1).
- A request body larger than 1 MiB: 413 (D-035).
