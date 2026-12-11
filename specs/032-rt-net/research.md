# Research: 032 `rt:net`

## R1. Own resolver

- Decision: D-007.
- Reason: c-ares would need a C library and its own event loop integration; a resolver on the engine's UDP sockets fits the per-core model.

## R2. `tls-alpn-01` first

- Decision: `tls-alpn-01` by default, `http-01` as the alternative.
- Reason: it needs only port 443, which rt already serves.
