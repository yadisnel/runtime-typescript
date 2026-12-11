# Research: 058 Toolchain distribution

## R1. Signed manifest

- Decision: Ed25519 over a SHA-256 manifest.
- Reason: one small key, verification in shell through `rt`'s embedded verifier or `openssl` when present.
