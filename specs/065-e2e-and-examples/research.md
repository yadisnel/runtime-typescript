# Research: 065 System tests and examples

## R1. Browsers without npm

- Decision: drive headless Chromium and Firefox through their protocols from Rust.
- Reason: npm is not part of the repository's product paths, and a small client of the protocols covers what the tests need.
