# Research: 018 Incremental compilation and cache

## R1. Content hashes, no timestamps

- Decision: keys from content only.
- Reason: timestamps break across checkouts, containers and clock skew; content hashing with BLAKE3 costs microseconds
  per module.
