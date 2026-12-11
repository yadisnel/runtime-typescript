# Specification 057: Performance

**Branch**: `057-performance` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M4 · **Source**: design document chapter 14 and principle VIII.

## Summary

Chapter 14 sets design targets, not measurements: throughput of the same order as Rust services, a stable p99 with
no collector spikes, startup under 50 ms, an executable under 20 MB, a few kilobytes per request in flight, and under
300 ms from save to reload. This specification turns each target into a reproducible scenario in `bench/`, with the
same application written for rt, Node, Bun and Rust with axum on the same database schema and machine, the method of
measurement, and the gate scenario every hot-path change runs.

## User stories

### Story 1: know where rt stands (P1)

As the owner, I want every target of chapter 14 measured against Node, Bun and axum on the same machine.

Independent test: `bench/run.sh` for every scenario writes results that the report page lists.

### Story 2: catch regressions (P1)

As a developer, I want hot-path changes measured before merge.

Independent test: the `reference` scenario in the gate of the constitution flags a 15 % slowdown.

## Requirements

### Functional requirements

- **FR-001**: Every scenario of `contracts/api-bench.md` exists with its applications, load generator settings and target.
- **FR-002**: The comparison applications in `bench/apps/` (Node 24, Bun, Rust axum with `tokio-postgres`,
  and a Rust `reqwest` client for 034) implement the same endpoints, schema and response bodies as the rt application.
  The Rust ones are separate Cargo projects listed in the workspace's `exclude`, with their own lock files, built only
  inside the benchmark image; `check-deps` (001) never sees them and their dependencies never reach the product
  (D-046).
- **FR-003**: Runs pin server cores and load-generator cores apart, run on an idle machine, discard warm-up, repeat at least three rounds and report mean and spread; results include CPU model, core count, kernel, versions of every runtime and the commit.
- **FR-004**: Results are JSON in `bench/results/<date>-<scenario>.json` and the summary table in `bench/README.md` is generated from them.
- **FR-005**: The `reference` scenario runs in under 10 minutes and fails when a metric is more than 10 % worse than the stored baseline outside the spread.
- **FR-006**: Scenarios run on `linux-x64` and `linux-arm64`.

### Success criteria

- **SC-001**: Every scenario has results for the four runtimes on both architectures before 057 closes.
- **SC-002**: The `reference` gate detects a deliberate 15 % slowdown and passes an unchanged build three times in a row.
- **SC-003**: Results reproduce within their spread across two runs on the same machine.

## Edge cases

- A runtime that cannot run a scenario (Bun with a missing driver): the cell says so with the reason.
- Thermal throttling detected by the CPU frequency counters during a round: the round is discarded and repeated.
