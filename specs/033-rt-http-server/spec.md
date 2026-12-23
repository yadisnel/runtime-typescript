# Specification 033: `rt:http` server

**Branch**: `033-rt-http-server` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: security review of 11-12-2026 (D-054); Next.js `redirects`, `rewrites`, `trailingSlash`, `basePath` and multi-domain routing (review D-039); design document sections 6.3 to 6.5, 7.4 and the `rt:http` row of 12.1; decisions D-021, D-025, D-035.

## Summary

The HTTP server of rt serves HTTP/1.1 and HTTP/2 on every core, with TLS inside the runtime. An application is a
`fetch` handler (section 6.3), or a tree of route files under `src/routes/` (section 6.4) whose router is generated at
build time as a decision tree with no regular expressions at run time, or programmatic routes. Route files export one
handler per HTTP method; middleware receives a typed, extensible context and the next step (section 6.5). Parameters,
query strings and bodies decode into declared types with validation generated from the types. The module also has
cookies with safe defaults, CORS, compression, security headers, rate limiting, static files and request logs. The
HTTP/1.1 parser and writer come from the engine (002); HTTP/2 is rt's own (D-025).

## User stories

### Story 1: routes from files (P1)

As a developer, I want `src/routes/api/users/[id].ts` with `export async function GET(ctx: Ctx<{ id: i64 }>)` to become `GET /api/users/:id` with a typed `id`.

Independent test: the `rest-api` example: every route answers, a non-numeric `id` answers 404, unknown methods 405 with `Allow`.

Acceptance scenarios:

1. Given `GET /api/users/12`, when served, then the handler gets `ctx.params.id === 12` as an `i64`.
2. Given `DELETE` on a route that exports only `GET`, then the response is 405 with `Allow: GET, HEAD`.

### Story 2: typed middleware context (P1)

As a developer, I want what a middleware adds to `ctx` to be typed in my handlers.

Independent test: the middleware of section 6.5 sets `user`; a handler reading `ctx.state.user` type-checks; reading an unset key does not.

### Story 3: HTTP/2 and TLS (P1)

As someone who serves browsers, I want HTTP/2 over TLS from the executable without a proxy.

Independent test: h2spec and an HTTP/1.1 conformance suite against the server.

### Story 4: protection by default (P2)

As someone who runs a public API, I want limits, security headers and rate limiting on by default or one line away.

Independent test: the limit tests of D-035 and a rate-limit test.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-http-server.md` exists with its behaviour.
- **FR-002**: The server runs on every core with the listeners of 002; a connection and its streams stay on their core.
- **FR-003**: HTTP/1.1 uses the sans-I/O parser and writer of `rt-http-proto` (copied from `teseladb-http`, no `unsafe`) over the
  engine's sockets, in place of the engine's own parser that the M0 server of 014 uses, with keep-alive, pipelining, chunked encoding, `Expect: 100-continue` and the limits of D-035; headers are parsed without copying.
- **FR-004**: HTTP/2 is negotiated by ALPN or `h2c` prior knowledge and implements RFC 9113 framing, HPACK (RFC 7541), flow control, RFC 9218 priorities, `GOAWAY` on shutdown and the stream limit of D-035.
- **FR-005**: The router is generated at build time from route files (006) and from literal `router` arrays as a decision tree on path segments; static segments win over parameters, parameters over catch-alls.
- **FR-006**: Route files export `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE` and `OPTIONS`; `HEAD` falls back to `GET` without body; unknown methods answer 405 with `Allow`; `OPTIONS` without a handler answers with `Allow`.
- **FR-007**: Middleware files (`src/middleware.ts` and per-folder `middleware.ts`) wrap the routes of their folder in order root to leaf; `ctx.set` keys are typed downstream.
- **FR-008**: Path parameters, query strings and bodies decode into their declared types with the validators of 048; errors answer 404 (path) or 400 (query and body) with a problem list in JSON (RFC 9457).
- **FR-009**: Responses stream as they are produced; `ctx.file` and `serveDir` use `sendfile`; `ETag`, `If-None-Match`, `Last-Modified` and ranges are supported.
- **FR-010**: Cookies default to `Secure`, `HttpOnly`, `SameSite=Lax`; `securityHeaders` and `requestLog` are installed by default and can be configured or turned off in `rt.toml`.
- **FR-011**: `HttpError` maps to a response with its status; any other uncaught error follows 005 FR-012.
- **FR-012**: The server publishes the metrics of 053 per route: requests, latency histogram, status classes, bytes, open connections and streams.
- **FR-013**: `rt.toml` `[[redirects]]` (source pattern, destination with parameters, permanent or temporary, optional `has` conditions on host, header, cookie or query) and `[[rewrites]]` (internal or to another origin through the HTTP client) are in the executable and the server follows them before the program sees the request; `[routing] trailing_slash = "never" | "always"` redirects with 308 to the canonical form; `[routing] base_path` mounts the application under a prefix.
- **FR-014**: Routes can be scoped to hosts with `src/routes/(host=api.example.com)/…` folders and `[routing] hosts`, so one executable serves several domains with their own routes.
- **FR-015**: HTTP/2 resists the known abuse patterns: Rapid Reset (CVE-2023-44487) by counting streams reset by the client per connection and sending `GOAWAY` with `ENHANCE_YOUR_CALM` past `limits.h2.resets_per_second`; `CONTINUATION` floods by capping the total header block at `limits.headers`; HPACK bombs by capping the dynamic table at 4 KiB and the decoded header size; `PING`, `SETTINGS`, `PRIORITY_UPDATE` and `WINDOW_UPDATE` floods by per-connection rate limits; zero-window stalls by the idle timeout; each closing the connection with its error code and a metric.
- **FR-016**: Requests with a `Content-Encoding` body are refused with 415 unless the route opts in with `decodeBody: ["gzip", "br", "zstd"]`, and decoding then stops at `limits.body` of decoded bytes; multipart bodies are limited by `limits.multipart_parts` (100), `limits.multipart_files` (10) and `limits.multipart_part` (the body limit) besides the total.

### Success criteria

- **SC-001**: HTTP/1.1 conformance (the request parsing tests of the engine plus RFC 9112 cases) and h2spec pass fully.
- **SC-002**: TechEmpower plaintext and JSON on 16 cores at least 90 % of the same handlers on axum on the same machine (057).
- **SC-003**: Routing a request among 1,000 routes under 50 ns.
- **SC-004**: Every redirect, rewrite, trailing-slash and host case of the routing corpus answers as declared, with no regular expression evaluated at run time.
- **SC-005**: Each abuse pattern has a test client that triggers it; the server answers as specified and keeps serving other connections at full rate (h2load in parallel within 10 %).

## Edge cases

- A request line over 8 KiB: 414.
- An HTTP/2 client that never reads (flow control stall): the stream is reset after the idle limit.
- A TLS 1.2 connection near the record limit of its key (032 FR-014): HTTP/1.1 answers with `Connection: close` and
  HTTP/2 sends `GOAWAY`, and the connection closes after the responses in progress.
- Two route files mapping to the same pattern: `route::duplicate` at build time (006).
