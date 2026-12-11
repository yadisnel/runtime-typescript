# Tasks: 053 Observability

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/metrics/tests/`: scrape tests with the built-in metric list; fail first (FR-003)
- [ ] T002 [US2] `std/metrics/tests/`: OpenTelemetry collector fixture and parent-link tests; fail first (FR-004)

## Phase 2: the modules
- [ ] T003 [US1] `std/metrics/`, `std/trace/` and `crates/rt-std-telemetry`: `metrics.counter`, `metrics.gauge`, `metrics.histogram`, `Counter.prototype.inc`, `Gauge.prototype.set`, `Histogram.prototype.observe`, `Histogram.prototype.time`, `metrics.collect`, `trace.span`, `Span.prototype.setAttribute`, `Span.prototype.addEvent`, `Span.prototype.recordError`, `trace.current`, `trace.inject` (FR-001, FR-002, FR-004, FR-005, FR-006)
- [ ] T004 [US1] `std/metrics/`, `std/trace/` and `crates/rt-std-telemetry`: `trace.extract`, `configureTelemetry`, `/_rt/metrics`, `/_rt/health`, `/_rt/live` (FR-001, FR-004, FR-006, FR-007)
- [ ] T005 `crates/rt-std-telemetry/src/metrics.rs`: per-core storage and export merge (FR-002)
- [ ] T006 `crates/rt-std-telemetry/src/otlp.rs`: OTLP exporter thread and buffers (FR-005)
- [ ] T007 `crates/rt-std-telemetry/src/spans.rs`: samplers (FR-006)
- [ ] T008 `crates/rt-std-telemetry/src/spans.rs`: instrumentation of the modules with semantic conventions (FR-008)

## Production insights

- [ ] T009 [US3] `crates/rt-std-telemetry/tests/report.rs`: Sentry-compatible test server with privacy checks; fail first (FR-010, SC-006)
- [ ] T010 [US4] `std/ui/client/tests/vitals.test.ts`: RUM browser test; fail first (FR-011)
- [ ] T011 [US5] `crates/rt-std-telemetry/tests/profile.rs`: profile under load; fail first (FR-013)
- [ ] T012 [US3] `std/http/insights.ts`, `std/ui/client/vitals.ts` and `crates/rt-std-telemetry/src/{profile.rs, report.rs}`: `onRequestError`, `reportTo`, `Web Vitals`, `/_rt/vitals`, `client errors`, `/_rt/debug/profile`, `/_rt/debug/heap`, `rt build --analyze` (FR-009, FR-010, FR-011, FR-012, FR-013, FR-014)
- [ ] T013 `crates/rt-std-telemetry/src/report.rs`: server-side source maps for islands (FR-012)
- [ ] T014 `crates/rt-cli/src/analyze.rs`: size report with the previous build (FR-014)
- [ ] T015 profiling overhead measurement, and a test for every entry of `contracts/api-insights.md` (SC-004, SC-005)
## Phase 3: closing
- [ ] T016 `docs/tracking.md`: recording cost measurements (SC-002)
- [ ] T017 `docs/tracking.md`: coverage at 95 % (SC-001, SC-003)

