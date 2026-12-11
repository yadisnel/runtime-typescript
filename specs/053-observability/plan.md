# Implementation plan: 053 Observability

**Branch**: `053-observability` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript API over per-core storage and an exporter thread in Rust; the engine's metrics registry is the base.

## Technical context

- Languages: rt TypeScript and Rust.
- Testing: OpenTelemetry Collector and Prometheus in Docker.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Every symbol has a static type |
| II. One core | Complies | State per core; nothing shared mutable |
| III. One compiler | Complies | Tests run in development and release builds |
| IV. Linux | Complies | Both targets |
| V. Batteries | Complies | Module of the standard library |
| VI. Secure | Complies | Inputs validated; errors with stable codes |
| VII. Verification first | Complies | Tests of each symbol before it |
| VIII. Performance | Complies | Budget below |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies |  |

## Structure

```text
std/metrics/  std/trace/
crates/rt-std-telemetry/src/{metrics.rs, export_prom.rs, spans.rs, otlp.rs}
std/http/insights.ts
std/ui/client/vitals.ts
crates/rt-std-telemetry/src/{profile.rs, report.rs, vitals.rs}
crates/rt-cli/src/analyze.rs
```

## Performance budget

SC-002.

Production insights: SC-005.

## Complexity tracking

None.
