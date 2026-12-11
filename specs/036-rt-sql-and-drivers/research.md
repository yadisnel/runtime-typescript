# Research: 036 `rt:sql` and its drivers

## R1. Own protocol drivers

- Decision: D-026.
- Reason: existing Rust drivers are tied to another async runtime; the protocols are documented and stable.

## R2. Prepared records, as sqlx offline mode

- Decision: D-045.
- Reason: checks against the real database's own parser and type system, without a network at build time.
