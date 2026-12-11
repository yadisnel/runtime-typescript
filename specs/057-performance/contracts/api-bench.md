# Contract: the benchmark scenarios

Scenarios, their method and targets.

### `bench/run.sh`

```ts
bench/run.sh <scenario> [--rounds 3] [--cores 16] [--targets rt,node,bun,axum] [--out bench/results/]
```

Builds each application, pins server and load generator to separate cores, runs warm-up and the rounds, writes JSON results with the machine description and prints the table with spread.

### `scenario plaintext`

```ts
TechEmpower plaintext: GET /plaintext, pipelined 16, 256 to 16,384 connections
```

Throughput target: same order as axum (chapter 14).

### `scenario json`

```ts
TechEmpower JSON serialization
```

Same order as axum.

### `scenario db`

```ts
TechEmpower single query, multiple queries (20), fortunes, updates on PostgreSQL 17
```

Same order as axum with `tokio-postgres`.

### `scenario latency`

```ts
Constant-rate load with `wrk2` and `oha` at 50 % and 80 % of the measured maximum, HDR histogram
```

p99 stable over 10 minutes with no GC spikes (p99.9 within 2 × p50).

### `scenario startup`

```ts
Time from `exec` to the first 200 on `/_rt/health`
```

Under 50 ms.

### `scenario size`

```ts
`rt build --release` of `examples/fullstack`, stripped
```

Under 20 MB.

### `scenario slow-clients`

```ts
10,000 connections sending one byte per second with requests in flight
```

Memory per in-flight request: a few KiB (under 8 KiB).

### `scenario dev-cycle`

```ts
`examples/modules-200`: save a route file, time to the new response under `rt dev`
```

Under 300 ms.

### `scenario reference`

```ts
The subset run by the constitution's gate on hot-path changes: plaintext, json, latency at 50 %, startup
```

A change worse by more than 10 % is justified or reverted (principle VIII).
