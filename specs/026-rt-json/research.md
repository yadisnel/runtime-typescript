# Research: 026 `rt:json`

## R1. Structural scanning

- Decision: simdjson-style two-stage parsing, written from the published paper (Langdale and Lemire, "Parsing gigabytes of JSON per second", VLDB Journal 2019).
- Reason: it is the fastest known approach and the paper describes it fully.
