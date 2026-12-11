# Specification 038: `rt:log`

**Branch**: `038-rt-log` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: design document section 13.1 (structured logs with a buffer per core and a flusher thread) and the `rt:log` row of 12.1.

## Summary

`rt:log` writes structured logs. Each core formats its entries into its own buffer, and a separate thread writes the
buffers out, so logging never blocks a core on I/O. Entries carry the trace id of the current request automatically,
fields are typed values serialized by generated encoders, sensitive fields are masked, and levels are set globally or
per module. Output is JSON in release builds and readable text under `rt dev`. `console` (019) goes through the same
buffers.

## User stories

### Story 1: logs that never block (P1)

As someone who runs an rt server, I want logging at `info` on every request without hurting latency.

Independent test: the plaintext scenario with one `info` line per request; throughput within 5 % of no logging.

Acceptance scenarios:

1. Given `log.info("visit", { route })` inside a handler, when written, then the JSON line has `time`, `level`, `msg`, `route`, `trace_id`, `core` and `module`.

### Story 2: no secrets in logs (P1)

As someone responsible for security, I want passwords and tokens never written.

Independent test: fields named in `redact` and the defaults appear as `"[redacted]"`.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-log.md` exists with its behaviour.
- **FR-002**: Each core has a lock-free single-producer ring buffer (default 4 MiB); one flusher thread drains every core's buffer to the output with `writev`; when a buffer is full the entry is dropped and `rt_log_dropped_total` grows, never blocking the core.
- **FR-003**: Entries include `time` (RFC 3339 with microseconds), `level`, `msg`, `module`, `core`, the current `trace_id` and `span_id` (053) and the fields.
- **FR-004**: Levels are set with `RT_LOG`, `rt.toml` or `configureLog`, per module; a disabled level costs one branch.
- **FR-005**: Redaction applies to field names at any depth, with the default list of the contract.
- **FR-006**: File output rotates by size and keeps the configured number of files.
- **FR-007**: `fatal` writes synchronously, flushes every buffer and exits with code 1.
- **FR-008**: `console` methods write through the same buffers (019 FR-015).

### Success criteria

- **SC-001**: Every symbol has tests.
- **SC-002**: Logging one `info` line per request costs under 5 % of plaintext throughput.
- **SC-003**: An `info` call at a disabled level costs under 1 ns.

## Edge cases

- A process killed with `SIGKILL`: entries still in buffers are lost; with `SIGTERM` buffers are flushed during shutdown (054).
- A field value with a cycle: printed as `"[cycle]"`.
