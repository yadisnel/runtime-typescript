# Specification 034: `rt:http` client

**Branch**: `034-rt-http-client` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: security review of 11-12-2026 (D-054); the `rt:http` row of section 12.1 (HTTP/1.1 and HTTP/2 client) and figure 1 (`fetch`); decisions D-049, D-025.

## Summary

The HTTP client of rt keeps a connection pool per core, uses the engine's HTTP/1.1 code and rt's own HTTP/2,
negotiates by ALPN, retries idempotent requests with backoff, follows redirects, honours proxy environment variables
and keeps cookies only in an explicit jar. `fetch` of 021 is this client with its default options. JSON helpers decode
responses into declared types with validation.

## User stories

### Story 1: calling an upstream API (P1)

As a developer, I want `client.getJson<User>(url)` to return a typed value or a clear error.

Independent test: a local test server returning valid JSON, invalid JSON, 500 and slow responses.

Acceptance scenarios:

1. Given a 503 response, when `getJson` runs with `retry: { attempts: 3 }`, then it retries a GET twice with backoff and throws `HttpClientError` with status 503 after the third.

### Story 2: connections reused per core (P1)

As someone who calls an upstream service at high rate, I want connections reused per core with HTTP/2 multiplexing.

Independent test: 10,000 requests from 4 cores to an HTTP/2 upstream; at most 4 connections open.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-http-client.md` exists with its behaviour.
- **FR-002**: Each core has its own pool per origin; connections never move between cores.
- **FR-003**: HTTP/2 is used when ALPN selects it, multiplexing requests on one connection per origin per core; HTTP/1.1 connections are reused with keep-alive.
- **FR-004**: Retries apply only to idempotent methods (`GET`, `HEAD`, `OPTIONS`, `PUT`, `DELETE`) and to connection errors and 502, 503, 504 and 429 (honouring `Retry-After`).
- **FR-005**: Redirects follow the Fetch rules (method change on 303, credentials dropped across origins).
- **FR-006**: Proxies follow `HTTP_PROXY`, `HTTPS_PROXY` and `NO_PROXY`, with `CONNECT` tunnels for HTTPS.
- **FR-007**: Timeouts, `AbortSignal` and the request's own signal cancel in-flight requests and release the connection.
- **FR-008**: Trace context is propagated in `traceparent` (053).
- **FR-009**: Requests built from untrusted URLs go through the outbound policy: `fetch` and `httpClient` refuse by default destinations in loopback, private (RFC 1918, RFC 4193), link-local, carrier-grade NAT, multicast and cloud metadata ranges (169.254.169.254, `fd00:ec2::254`), checked after DNS resolution and again on every redirect and every connection (no DNS rebinding window); `allowPrivate: true` or `[http.client] allow = ["10.0.0.0/8"]` opts in for internal services; the image route (051) and webhooks use the strict policy with HTTPS only.

### Success criteria

- **SC-001**: Every symbol has tests against a local test server.
- **SC-002**: At least 90 % of the requests per second of `reqwest` on the same machine and upstream (057).
- **SC-003**: No connection leak after 10^6 requests with random cancellations.
- **SC-004**: The SSRF corpus (literal addresses, decimal and octal forms, IPv6 mapped IPv4, DNS names that resolve to private addresses, redirects to private addresses, DNS rebinding between check and connect) is refused 100 %.

## Edge cases

- An upstream that closes a pooled connection: the request is retried once on a new connection when nothing was sent.
- A response without `Content-Length` over HTTP/1.1: read until close.
