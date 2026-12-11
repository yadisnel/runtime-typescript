# Specification 046: `rt:crypto`

**Branch**: `046-rt-crypto` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: the `rt:crypto` row of section 12.1 (SHA-2, BLAKE3, HMAC, AES-GCM, ChaCha20, Ed25519, secure random); decisions D-049, D-046.

## Summary

`rt:crypto` is the synchronous, typed cryptography module for server code: hashes (SHA-2 and BLAKE3), HMAC,
authenticated encryption (AES-GCM, ChaCha20-Poly1305, XChaCha20-Poly1305) with an easy `seal` and `open` for tokens,
signatures (Ed25519, ECDSA, RSA), key derivation (HKDF, PBKDF2, Argon2id), X25519, secure random values and
constant-time comparison. It runs on `rt-crypto`, TeselaDB's primitives that TLS already uses, plus the imported BLAKE3 and an Argon2id written
from RFC 9106 (D-049). Expensive
operations (Argon2id, PBKDF2, RSA key generation) run on the blocking pool. `crypto.subtle` (021) is the standard
asynchronous API over the same code.

## User stories

### Story 1: seal and verify tokens (P1)

As a developer, I want to encrypt a session payload into a string and get it back only if nobody changed it.

Independent test: seal, tamper with one character, open: `ERR_CRYPTO_AUTH`.

Acceptance scenarios:

1. Given `aead.open(key, aead.seal(key, "x"))`, then the result is the bytes of `"x"`.

### Story 2: correct primitives (P1)

As someone responsible for security, I want every primitive checked against official vectors.

Independent test: NIST CAVP and Wycheproof vectors for every algorithm.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-crypto.md` exists with its behaviour.
- **FR-002**: Algorithms run on `rt-crypto` except BLAKE3 (`rt-blake3`, imported) and Argon2id (`rt-argon2`, written
  from RFC 9106 and its test vectors).
- **FR-003**: Comparisons of secrets are constant-time; secret keys are zeroed when their buffers are freed.
- **FR-004**: Argon2id, PBKDF2 and RSA key generation run on the blocking pool (002) so cores never stall.
- **FR-005**: Random values come from `getrandom(2)` through a per-core buffer refilled from the kernel; no user-space generator.
- **FR-006**: Errors are `CryptoError` with the codes of the contract and never include key material.

### Success criteria

- **SC-001**: NIST CAVP and Wycheproof vectors pass for every algorithm.
- **SC-002**: Hashing and AEAD throughput within 5 % of `rt-crypto` called from Rust, and SHA-256 and AES-GCM within
  20 % of OpenSSL 3 on the same machine.
- **SC-003**: Constant-time tests (dudect statistics) find no leak in `constantTimeEqual`, `hmac.verify` and `aead.decrypt`.

## Edge cases

- `aead.encrypt` with a reused nonce supplied by the caller: allowed (the caller owns it) and flagged by `rt lint` (`lint::static-nonce`) when the nonce is a constant.
- An Argon2id memory parameter over the core's limit: `ERR_CRYPTO_INPUT`.
