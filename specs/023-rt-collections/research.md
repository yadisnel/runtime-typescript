# Research: 023 `rt:collections`

## R1. Swiss tables

- Decision: SIMD group probing (16 control bytes) as in Abseil and Rust's `hashbrown`.
- Reason: the fastest known open-addressing layout for lookups.
