# Research: 053 Observability

## R1. Per-core metrics

- Decision: the engine's per-shard metrics model.
- Reason: section 13.1; no contention.

## R2. pprof format

- Decision: CPU profiles in the pprof protobuf format.
- Reason: Go, Grafana Pyroscope and `go tool pprof` read it.
