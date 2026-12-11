# Research: 016 Diagnostics

## R1. Format

- Decision: the rustc-like format of section 4.3.
- Reason: it is the format the design document shows, and developers read it well.

## R2. SARIF

- Decision: SARIF 2.1.0 output.
- Reason: GitHub code scanning reads it, so CI can annotate pull requests.
