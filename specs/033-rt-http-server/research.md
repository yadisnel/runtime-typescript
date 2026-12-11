# Research: 033 `rt:http` server

## R1. HTTP/2 of its own

- Decision: D-025.
- Reason: existing Rust HTTP/2 crates are built on another async runtime.

## R2. Problem details

- Decision: RFC 9457 JSON for validation errors.
- Reason: a standard body clients can parse.
