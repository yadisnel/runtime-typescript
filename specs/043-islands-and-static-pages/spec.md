# Specification 043: Islands and static pages

**Branch**: `043-islands-and-static-pages` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: design document sections 8.2, 8.4 and 8.5, section 4.1 (client output); decisions D-012, D-028.

## Summary

Only components wrapped in `island()` send JavaScript to the browser; everything else is plain HTML. The compiler
emits, from the same typed IR as the server code, a small ES2022 module per island and a minimal client runtime;
islands hydrate by claiming the nodes the server rendered and connecting signals to them, loading when the page loads,
when they become visible, when the browser is idle or on first interaction. Island props must be serializable and the
compiler generates their serializer. Routes that do not depend on the request are prerendered at build time with
`comptime`, stored compressed in the executable and served from memory; a route can also declare a revalidation period
so each core regenerates its copy.

## User stories

### Story 1: interactivity where it is needed (P1)

As a user, I want pages that are interactive where they need to be and light everywhere else.

Independent test: the `fullstack` home page sends under 14 KiB of JavaScript with brotli: the runtime (6 KiB, D-028), the router of
067 (4 KiB) and two islands.

Acceptance scenarios:

1. Given the `Likes` island of section 8.2, when the page loads, then the button shows the server count and increments on click without a request.

### Story 2: pages served from memory (P1)

As someone who serves a marketing site, I want static pages prerendered and served from memory, compressed.

Independent test: a static route answers from memory with a precompressed brotli body and an `ETag`; latency p99 under 1 ms on loopback.

### Story 3: revalidation per core (P2)

As someone with a page that changes every few minutes, I want it regenerated in the background.

Independent test: `revalidate = "1s"` with a changing loader; each core serves the new content within 2 s.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-islands.md` exists with its behaviour.
- **FR-002**: Island modules are emitted from the IR by `rtc-client` as ES2022, printed with `swc_ecma_codegen`, minified with `swc_ecma_minifier`, content-hashed and served under `/_a/` (045).
- **FR-003**: The client runtime (`std/ui/client/`) is written in strict TypeScript, compiled by the same emitter and under 6 KiB with brotli (D-028).
- **FR-004**: Island props must be `Serializable`; otherwise `ui::island-props` naming the field; the serializer and deserializer are generated per props type.
- **FR-005**: Hydration claims existing DOM nodes and attaches signals and handlers without recreating them; a mismatch between server HTML and client expectations in development builds logs a warning with both versions and re-renders the island.
- **FR-006**: Load strategies follow the contract; islands of the same page share the runtime module and load in parallel with `modulepreload` hints.
- **FR-007**: Importing a `*.server.ts` module from island code is `module::server-in-client` unless through `query`, `action` or `stream` (044).
- **FR-008**: Routes with `prerender = true` are prerendered at build time through `comptime` with the confinement of 015, stored in `.rt_pages` with gzip and brotli variants, and served from read-only shared memory with `ETag` and `Cache-Control`.
- **FR-009**: Routes with `revalidate` are prerendered at build time and regenerated per core in the background at most once per period; requests are always served from the current copy.
- **FR-010**: Dynamic static routes take their parameters from `paths`.

### Success criteria

- **SC-001**: Every symbol has tests, including headless-browser hydration tests in Chromium and Firefox.
- **SC-002**: The `fullstack` home page sends under 14 KiB of JavaScript (brotli), of which the islands take at most
  4 KiB.
- **SC-003**: A static page served from memory at p99 under 1 ms on loopback.

## Edge cases

- An island inside an island: the inner one is part of the outer one's module.
- An island whose props contain a `decimal`: serialized as a string and revived as a `decimal` on the client.
