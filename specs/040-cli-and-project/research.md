# Research: 040 CLI and project

## R1. One binary

- Decision: every subcommand inside `rt`.
- Reason: section 6.1, one CLI like Deno and Bun.

## R2. API diff between releases

- Decision: compare the generated declarations of `rt:*` between the previous release and the candidate.
- Reason: a breaking change in a minor release is caught mechanically.
