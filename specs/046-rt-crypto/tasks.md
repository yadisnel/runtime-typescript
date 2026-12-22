# Tasks: 046 `rt:crypto`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: copied and imported code (D-046)

- [x] T001 `crates/rt-blake3` gains the portable and SIMD Rust paths of `blake3` at the commit of D-060, checked against its reference implementation and the official vectors, with a decision for their `unsafe`, `crates/rt-argon2` written from RFC 9106 with its vectors, `crates/rt-random` copied from `viuzi-random` and changed to call `getrandom(2)` instead of reading `/dev/urandom`, which a `FROM scratch` image may lack, recorded in the fix log of `docs/origin.md` (FR-002, FR-005)

## Phase 2: tests first
- [ ] T002 [US2] `std/crypto/tests/`: NIST CAVP and Wycheproof vector runners; fail first (FR-002, SC-001)
- [ ] T003 [US1] `std/crypto/tests/`: seal and open tests with tampering; fail first (FR-001)

## Phase 3: the module
- [ ] T004 [US1] `std/crypto/` and `crates/rt-std-crypto`: `hash.sha256`, `hash.sha384`, `hash.sha512`, `hash.blake3`, `hash.stream`, `hmac.sign`, `hmac.verify`, `aead.encrypt`, `aead.decrypt`, `aead.seal`, `aead.open`, `sign.ed25519.generate`, `sign.ed25519.sign`, `sign.ed25519.verify` (FR-001, FR-002, FR-003). The functions of the crate are done and tested; `std/crypto/` has yet to call them
- [ ] T005 [US1] `std/crypto/` and `crates/rt-std-crypto`: `sign.ecdsa.sign`, `sign.ecdsa.verify`, `sign.rsa.sign`, `sign.rsa.verify`, `kdf.hkdf`, `kdf.pbkdf2`, `kdf.argon2id`, `x25519.generate`, `x25519.agree`, `random.bytes`, `random.int`, `random.token`, `random.uuid`, `constantTimeEqual` (FR-001, FR-002, FR-003, FR-004, FR-005). The functions of the crate are done and tested; `std/crypto/` has yet to call them
- [ ] T006 [US1] `std/crypto/` and `crates/rt-std-crypto`: `keys.parsePem`, `keys.generateEcdsa`, `keys.generateRsa`, `CryptoError` (FR-001, FR-004, FR-006). The functions of the crate are done and tested; `std/crypto/` has yet to call them
- [ ] T007 constant-time paths and key zeroing in `crates/rt-std-crypto/src/secret.rs` (FR-003). The file is done; a `Bytes` with a secret has yet to be zeroed when the collector frees it
- [ ] T008 `crates/rt-std-crypto/src/lib.rs`: blocking pool for slow operations (FR-004)
- [ ] T009 `std/crypto/random.ts`: per-core random buffer (FR-005). `rt_std_crypto::random::Pool` is the buffer; each core has yet to keep one

## Phase 4: closing
- [ ] T010 `docs/tracking.md`: throughput comparison and constant-time statistics (SC-002, SC-003)
- [ ] T011 `docs/tracking.md`: coverage at 95 % (SC-001)

