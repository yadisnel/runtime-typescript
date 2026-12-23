# Specification 024: `rt:bytes`

**Branch**: `024-rt-bytes` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: the `rt:bytes` row of section 12.1.

## Summary

`rt:bytes` has byte buffers that do not copy: `Bytes`, an immutable, reference-counted-by-the-collector view that
slices in O(1); `BytesMut`, a growable buffer that freezes into `Bytes` without copying; and `Reader` and `Writer`
for binary formats with every integer width, both byte orders, LEB128 and zig-zag encodings. The network and file
modules hand out `Bytes` views over the engine's buffers, so parsing a protocol message never copies it.

## User stories

### Story 1: parse binary data without copies (P1)

As a library author of a binary protocol, I want to read fields from a received buffer without copying it.

Independent test: a Reader over a 1 MB frame reads 10^5 fields; the allocation counter shows no copy of the frame.

Acceptance scenarios:

1. Given `new Reader(bytes)`, when `u32be()` runs past the end, then `RangeError` `ERR_UNEXPECTED_END` is thrown and `position` is unchanged.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-bytes.md` exists with its signature and behaviour.
- **FR-002**: `Bytes.slice`, `Bytes.view`, `BytesMut.freeze` and `BytesMut.splitTo` never copy bytes; in development builds,
  writing to the `Uint8Array` behind a `Bytes.view` throws `TypeError` `ERR_VIEW_MUTATED`. `resize` and `transfer` of its
  `ArrayBuffer` throw it in every build, since they would leave the `Bytes` without its memory.
- **FR-003**: `Bytes` values received from `rt:net`, `rt:fs` and `rt:http` have the memory that the engine read into (D-082); it is released when the last `Bytes` that uses it dies (collector or arena).
- **FR-004**: Reads past the end throw `ERR_UNEXPECTED_END` without moving `position`; the numbers use unaligned loads and stores, the
  `load_bytes` and `store_bytes` of 009.
- **FR-005**: `constantTimeEquals` takes time independent of the contents, checked by a timing test with dudect-style statistics.

### Success criteria

- **SC-001**: Every symbol has tests, including boundary and error cases.
- **SC-002**: Reading 10^7 `u32le` values runs at memory bandwidth within 20 % of a Rust loop over the same buffer.
- **SC-003**: The constant-time test finds no leak at 10^6 measurements.

## Edge cases

- `Bytes.view` of a buffer later written: development builds detect it with a write-guard flag and throw `ERR_VIEW_MUTATED`.
- `BytesMut.reserve` beyond 2^48 bytes: `RangeError`.
