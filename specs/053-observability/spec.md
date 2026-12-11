# Specification 053: Observability

**Branch**: `053-observability` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M4 · **Source**: design document section 13.1, the `rt:metrics`, `rt:trace` row of 12.1; decisions D-037; review against modern frameworks (D-039); Next.js `instrumentation.ts` with `onRequestError`, `reportWebVitals`, bundle analysis; Go's pprof endpoints; design document section 13.1.

## Summary

An rt executable is observable without extra code. Metrics are counted per core without atomics and summed when
they are exported in the Prometheus format at `/_rt/metrics`: requests, latency per route, collector pauses, arena
sizes, open connections, pools, queues and the runtime's own counters. Traces follow OpenTelemetry: every request is a
server span, the context propagates through `await`, outgoing HTTP calls, SQL queries, Redis and NATS commands and
server functions get child spans, and spans are exported with OTLP from a separate thread. `/_rt/health` and
`/_rt/live` report readiness and liveness. Logs (038) carry the trace ids.


Logs, metrics and traces (038, 053) show how the server behaves. Teams running modern web applications also track
errors in an error tracker, measure what real visitors experience (Core Web Vitals), see errors that happen in the
browser, take CPU profiles of a live process, inspect memory, and watch the size of what they ship. This specification
adds those, each off by default where it costs something or exposes data, and restricted like the other `/_rt/`
endpoints.

## User stories

### Story 1: metrics without code (P1)

As someone who runs rt, I want useful metrics from a new project.

Independent test: scrape `/_rt/metrics` of `examples/rest-api` under load and check the built-in metric list of the contract.

Acceptance scenarios:

1. Given a request to `/api/users/12`, when metrics are scraped, then `rt_http_requests_total{route="/api/users/:id",method="GET",status="2xx"}` has grown by one.

### Story 2: one trace per request (P1)

As someone who debugs latency, I want a trace showing the handler, its SQL queries and its outgoing calls.

Independent test: an OpenTelemetry collector in Docker receives spans with correct parents.

### Story 3: errors reach the tracker (P1)

As someone on call, I want every server and island error in the error tracker with its TypeScript stack.

Independent test: a Sentry-compatible test server receives server and island errors with mapped stacks and no personal data.

### Story 4: real-user performance (P2)

As a product owner, I want the Web Vitals of real visitors per route.

Independent test: a browser test with RUM on; the histograms of LCP and INP per route grow.

### Story 5: a profile of the live process (P2)

As someone who tunes performance, I want a CPU profile of production without restarting.

Independent test: `/_rt/debug/profile?seconds=10` under load returns a pprof file whose top functions are TypeScript names.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-observability.md` exists with its behaviour.
- **FR-002**: Metrics are per-core values summed, maxed or merged at export; recording never takes a lock or an atomic operation.
- **FR-003**: The built-in metrics of `contracts/builtin-metrics.md` are always present.
- **FR-004**: Trace context propagates across `await`, timers, `submitTo` and server tasks; incoming `traceparent` is honoured; outgoing HTTP calls inject it.
- **FR-005**: Spans are buffered per core and exported over OTLP (HTTP with protobuf or JSON) by a separate thread; a full buffer drops spans and counts them.
- **FR-006**: Sampling follows the configured sampler and respects parent decisions.
- **FR-007**: `/_rt/metrics`, `/_rt/health` and `/_rt/live` follow D-037 and are restricted to `observability.allow`.
- **FR-008**: Instrumentation of `rt:http`, `rt:sql`, `rt:redis`, `rt:nats`, `rt:storage` and server functions uses OpenTelemetry semantic conventions.
- **FR-009**: Every entry of `contracts/api-insights.md` exists with its behaviour.
- **FR-010**: Error reports remove personal data: no cookies, no authorization headers, no bodies, IP addresses truncated to /24 and /48, user ids only when the application passes them.
- **FR-011**: Web Vitals collection follows the definitions of the web-vitals metrics (LCP, INP, CLS, FCP, TTFB) and is sampled; `/_rt/vitals` validates, size-limits and rate-limits beacons.
- **FR-012**: Island errors are mapped to TypeScript lines with source maps kept on the server and never served publicly.
- **FR-013**: Profiles use `perf_event_open` per core thread at 99 Hz, symbolized with `.rt_lines`; heap statistics come from the collector.
- **FR-014**: `rt build --analyze` reports sizes by section, module, island and asset with the change from the previous build.

### Success criteria

- **SC-001**: Every symbol has tests; the built-in metric list is checked by scraping.
- **SC-002**: Recording a counter costs under 3 ns; a span under 200 ns.
- **SC-003**: Spans from a request with two SQL queries and one HTTP call arrive at the collector with the right parent links.
- **SC-004**: Every entry has tests.
- **SC-005**: Profiling adds under 2 % CPU while active and nothing when inactive.
- **SC-006**: The error-report privacy test finds no cookie, header, body or full IP address in any report.

## Edge cases

- A high-cardinality label (user id): refused at declaration when the label set is unbounded (`lint::metric-cardinality` warns on labels from request data).
- The OTLP endpoint down: spans dropped after the buffer fills; a warning once per minute.
- The error tracker is down: reports are dropped after a bounded queue of 1,000 and counted.
- `perf_event_open` not permitted in the container: the endpoint answers 503 with the reason (`perf_event_paranoid`).
