# Specification 035: `rt:ws` and `rt:sse`

**Branch**: `035-rt-ws-sse` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: design document section 9.4 and the `rt:ws`, `rt:sse` row of 12.1; decision D-005.

## Summary

`rt:ws` upgrades HTTP requests to WebSockets on the engine's WebSocket server and connects as a client; `rt:sse`
serves and consumes Server-Sent Events. A WebSocket or SSE connection lives on the core that accepted it. Topics and
`ws.publish` reach subscribers on every core through `rt:core` broadcast channels, and across machines through a Redis
or NATS backend (030). Server functions of kind `stream` (044) use these transports.

## User stories

### Story 1: real-time chat (P1)

As a developer of a chat, I want sockets that subscribe to rooms and messages that reach every subscriber on every core.

Independent test: the chat example with 4 cores and 1,000 sockets; every message reaches every member once.

Acceptance scenarios:

1. Given 1,000 sockets in room `a` spread across 4 cores, when one publishes, then all 1,000 receive the message once, with no duplicate.

### Story 2: live updates over SSE (P1)

As a developer, I want a handler that returns an async iterable and streams it as SSE with reconnection.

Independent test: an SSE endpoint consumed by `EventSource` with a forced disconnect; the client resumes from `Last-Event-ID`.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of the two contracts exists with its behaviour.
- **FR-002**: WebSockets follow RFC 6455 with `permessage-deflate` (RFC 7692), autobahn-tested; control frames, fragmentation and UTF-8 validation of text frames are handled by the engine's code.
- **FR-003**: Backpressure: `bufferedAmount` beyond `maxBuffered` closes with 1009; messages over `maxMessage` close with 1009.
- **FR-004**: Topics are per core; `ws.publish` copies once per core through `rt:core` channels; with a Redis or NATS backend publishing reaches every process.
- **FR-005**: SSE follows the HTML Living Standard for `text/event-stream`, with heartbeats and per-event arenas.
- **FR-006**: Client classes `WebSocket` and `EventSource` follow the WHATWG standards; `ws.connect` and `sseClient` add async iteration and typed validation.
- **FR-007**: Uncaught errors in handlers close the socket with 1011 or end the stream with an `error` event (005 FR-013).

### Success criteria

- **SC-001**: Every symbol has tests; the Autobahn test suite passes for server and client.
- **SC-002**: 1,000,000 idle WebSockets on 16 cores under 4 GiB of memory.
- **SC-003**: Publishing to 10,000 subscribers across 16 cores under 5 ms.

## Edge cases

- A client that never reads: closed after `maxBuffered`.
- An SSE client behind a proxy that buffers: heartbeats keep the connection alive; `X-Accel-Buffering: no` is set.
