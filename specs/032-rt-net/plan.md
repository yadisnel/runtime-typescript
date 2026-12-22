# Implementation plan: 032 `rt:net`

**Branch**: `032-rt-net` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript API over the engine's POSIX stack, `rt-tls` and the own resolver.

## Technical context

- Languages: rt TypeScript and Rust; `rt-tls`, `rt-crypto`, `rt-x509` (D-049).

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
std/net/{mod.ts, tcp.ts, udp.ts, tls.ts, dns.ts, unix.ts, ip.ts, tests/}
crates/rt-std-net/src/{tls.rs, connect.rs, dns/, ip.rs}
crates/rt-std-net/src/acme/{client.rs, jose.rs, error.rs, challenges.rs, renew.rs, store.rs}
crates/rt-cli/src/cmd/tls.rs
crates/rt-tls/
crates/rt-crypto/
crates/rt-x509/
crates/rt-roots/
fuzz/targets/{tls_server.rs, tls_client.rs, x509.rs, dns_response.rs, acme_response.rs}
```

## Performance budget

SC-003.

Automatic HTTPS: Issuance under 30 s against a local CA.

## Complexity tracking

None.
