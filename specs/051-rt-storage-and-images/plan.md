# Implementation plan: 051 `rt:storage` and image transforms

**Branch**: `051-rt-storage-and-images` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript API over an S3 client in Rust and the codecs of 045.

## Technical context

- Languages: rt TypeScript and Rust.
- Testing: MinIO in Docker.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Every symbol has a static type |
| II. One core | Complies | State per core; nothing shared mutable |
| III. One compiler | Complies | Tests run in development and release builds |
| IV. Linux | Complies | Both targets |
| V. Batteries | Complies | Module of the standard library |
| VI. Secure | Complies | Inputs validated; errors with stable codes |
| VII. Verification first | Complies | Tests of each symbol before it |
| VIII. Performance | Complies | Budget below |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies |  |

## Structure

```text
std/storage/{mod.ts, s3.ts, local.ts, image.ts, tests/}
crates/rt-std-storage/src/{sigv4.rs, s3.rs, multipart.rs, answer.rs, xml.rs}
fuzz/targets/s3_answers.rs
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
