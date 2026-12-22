# Implementation plan: 046 `rt:crypto`

**Branch**: `046-rt-crypto` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript API over `rt-crypto`, `rt-blake3` and `rt-argon2`.

## Technical context

- Languages: rt TypeScript and Rust.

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
std/crypto/{mod.ts, hash.ts, hmac.ts, aead.ts, sign.ts, kdf.ts, random.ts, keys.ts, tests/}
crates/rt-std-crypto/src/{lib.rs, error.rs, secret.rs, hash.rs, hmac.rs, aead.rs, sign.rs, kdf.rs, x25519.rs, random.rs, keys.rs}
crates/rt-crypto/      XChaCha20-Poly1305 and the generation of RSA keys are new in the copy
crates/rt-argon2/      Argon2id written from RFC 9106
crates/rt-blake3/      imported from blake3 (D-060, D-070)
crates/rt-random/      copied from viuzi-random
```

## Performance budget

SC-002.

## Complexity tracking

None.
