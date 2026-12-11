# Specification 027: `rt:encoding`

**Branch**: `027-rt-encoding` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: the `rt:encoding` row of section 12.1 (base64, hex, URL encoding, CSV, msgpack, protobuf).

## Summary

`rt:encoding` turns data into text or bytes and back: base64 (standard and URL), base32 (RFC 4648 and Crockford),
hex, URL components and forms, CSV with typed rows and streaming, MessagePack with per-type codecs, Protocol Buffers
from a `.proto` source compiled at build time, and UTF-16.

## User stories

### Story 1: CSV in and out (P1)

As a developer importing spreadsheets, I want CSV rows parsed into typed objects with row errors I can show.

Independent test: the RFC 4180 corpus and a 1 GB streaming import.

Acceptance scenarios:

1. Given a header row `id,name` and `T = { id: i64; name: string }`, when parsed, then rows are typed objects; a row with `id=x` gives a `ValidationError` with the row number.

### Story 2: binary formats (P2)

As a developer of a service, I want MessagePack and Protocol Buffers codecs generated from types.

Independent test: round trips against the reference implementations' test vectors.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-encoding.md` exists with its behaviour.
- **FR-002**: base64, base32 and hex use SIMD where available and reject malformed input with stable codes.
- **FR-003**: CSV follows RFC 4180 with the contract's options, validates rows against `T` and streams with backpressure.
- **FR-004**: MessagePack codecs are generated per type and support the timestamp extension.
- **FR-005**: Protocol Buffers schemas compile at build time from proto3 source; unknown fields are preserved.
- **FR-006**: URL and form encoding follow RFC 3986 and the WHATWG `application/x-www-form-urlencoded` rules.

### Success criteria

- **SC-001**: Every symbol has tests and the published test vectors pass (RFC 4648, msgpack test suite, protobuf conformance subset for proto3 binary).
- **SC-002**: base64 encoding at least 4 GB/s on x86_64 with AVX2.
- **SC-003**: A 1 GB CSV import streams with under 32 MiB of extra memory.

## Edge cases

- CSV with a quoted field containing new lines: one field.
- base64 with whitespace: rejected in `strict`, skipped otherwise.
