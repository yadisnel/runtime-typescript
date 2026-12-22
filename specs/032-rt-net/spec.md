# Specification 032: `rt:net`

**Branch**: `032-rt-net` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 (automatic HTTPS: M4) · **Source**: design document section 5.6 and the `rt:net` row of 12.1; decisions D-049, D-007, D-021; review against modern frameworks (D-039) and production servers that terminate TLS themselves (Caddy); design document section 5.6; decisions D-041, D-042, D-049.

## Summary

`rt:net` has TCP, UDP, Unix sockets, TLS and DNS on the engine's POSIX network stack. Listeners open one socket per
core with `SO_REUSEPORT` (002), streams read into the engine's buffers and hand them out as `Bytes` without copying,
TLS runs on `rt-tls` (TeselaDB's TLS, D-049) inside the runtime with one configuration per core and certificate reload, and names resolve
through rt's own asynchronous DNS resolver with a per-core cache (D-007).


rt terminates TLS inside the runtime, without a proxy in front (section 5.6). A server that does that in production
must obtain and renew its certificates by itself, as Caddy does. This specification adds ACME (RFC 8555) with the
`tls-alpn-01` and `http-01` validation methods, renewal by one runner, distribution of the new certificate to every core and
replica, OCSP stapling and a status command. HTTP/3 stays at the edge (D-041).

## User stories

### Story 1: a TCP service on every core (P1)

As a developer of a custom protocol server, I want a listener that accepts on every core.

Independent test: an echo server with 1,000 connections on 8 cores; each core accepts a share.

Acceptance scenarios:

1. Given `tcp.listen("0.0.0.0", 7000)`, when clients connect, then each accepted stream stays on the core that accepted it.

### Story 2: TLS that interoperates (P1)

As a developer, I want TLS clients and servers that work with common peers.

Independent test: handshakes against OpenSSL `s_server` and `s_client` for TLS 1.2 and 1.3, ALPN, client certificates.

### Story 3: names that resolve fast (P2)

As a developer, I want lookups cached per core and honouring TTLs.

Independent test: a resolver test against a local DNS server with TTLs, truncation and CNAME chains.

### Story 4: HTTPS with one setting (P1)

As someone who deploys rt on a VM with a public address, I want `[tls] mode = "auto"` and my domain to be enough.

Independent test: against a Pebble ACME test server in Docker: issue, serve, renew after a forced expiry, keep serving during renewal.

Acceptance scenarios:

1. Given `mode = "auto"` and a reachable domain, when the executable starts, then within 30 s it serves HTTPS with a certificate from the test CA and HTTP redirects to HTTPS.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-net.md` exists with its behaviour.
- **FR-002**: TCP and Unix streams run on the engine's POSIX stack; reads return engine buffers as `Bytes` without copying.
- **FR-003**: `tcp.listen` opens one socket per core with the steering of D-021.
- **FR-004**: TLS uses `rt-tls` with `rt-crypto` and `rt-x509` (D-049), one configuration and session cache per core,
  the roots of `rt-roots`, ALPN, client certificates and certificate reload.
- **FR-005**: DNS follows D-007 with Happy Eyeballs for `tcp.connect`.
- **FR-006**: Errors are `NetError` with the codes of the contract.
- **FR-007**: Every entry of `contracts/api-acme.md` exists with its behaviour.
- **FR-008**: The ACME client follows RFC 8555 with RFC 8737 (`tls-alpn-01`) and `http-01`, ECDSA P-256 account and certificate keys, retries with backoff and the CA's rate-limit headers.
- **FR-009**: Renewal starts 30 days before expiry, or when a third of the validity is left if that is later, with random jitter, runs once across replicas that share storage, and swaps certificates on every core without dropping connections.
- **FR-010**: Keys are stored sealed with AES-256-GCM under the key named by `tls.storage_key`, which is read
  from the environment or a secret file and never from `rt.toml`; they are never printed or logged.
- **FR-011**: OCSP responses are stapled and refreshed; a must-staple certificate without a fresh response logs an error and keeps the last valid one.
- **FR-012**: Status is visible through `rt tls status` and the metrics `rt_tls_cert_expiry_seconds` per domain (053).
- **FR-013**: A TLS client follows the revocation policy of D-071. By default it asks for the OCSP response of the
  server and checks it. A response that says revoked, or one that does not check, fails the handshake. Without a
  response, or with one that says unknown, the handshake goes on, unless the certificate is must-staple (RFC 7633).
  With `ocsp: "required"` every server needs a response that says good. With `crl` every certificate of the path needs
  a current CRL.
- **FR-014**: No AES-GCM key protects more than 2^24 records of data (RFC 8446, section 5.5; RFC 9325, section 4.4).
  TLS 1.3 changes the key. TLS 1.2 has no key change without a renegotiation, which rt refuses, so the connection sends
  `close_notify` and the write fails with `ERR_TLS_KEY_LIMIT` without sending part of its data. From 15/16 of the limit
  the connection says that it should be replaced, and an HTTP server closes it after the response in progress (033).

### Success criteria

- **SC-001**: Every symbol has tests.
- **SC-002**: TLS interoperability with OpenSSL passes for each version, ALPN and client certificates.
- **SC-003**: An echo server reaches at least 90 % of the engine's raw echo throughput (002).
- **SC-004**: Every entry has tests against Pebble.
- **SC-005**: A renewal under 1,000 requests per second loses no request.
- **SC-006**: Every key written to storage is sealed (checked by reading the storage in the test).

## Edge cases

- A peer that resets during a TLS handshake: `ERR_TLS_HANDSHAKE` with the alert.
- A must-staple certificate whose server announces a response in TLS 1.2 and does not send it: `ERR_TLS_CERT`.
- An OCSP response without `nextUpdate`: it is current for ten days from `thisUpdate`.
- A session ticket of a server that needs an OCSP response: the session resumes while the response of the first
  handshake is current; after that the handshake is full.
- A DNS response larger than 512 bytes: retried over TCP.
- The certificate authority is down at renewal: retries with backoff until expiry minus 7 days, then logs at error level every hour.
- A domain that stops pointing to the server: validation fails and the error names the domain.
