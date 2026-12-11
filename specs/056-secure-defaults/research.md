# Research: 056 Secure defaults

## R1. Nonce-based CSP

- Decision: nonces per request for rt's scripts and styles.
- Reason: strict CSP without `unsafe-inline` while streaming SSR needs inline swap scripts.
