# Contract: production insights

Hooks, configuration, endpoints and the analyze report.

### `onRequestError`

```ts
function onRequestError(f: (error: Error, request: { method: string; path: string; route: string; traceId: string }, ctx: { kind: "page" | "endpoint" | "function" | "middleware" }) => void | Promise<void>): void;
```

Called for every uncaught error after 005's handling, for error trackers; runs off the response path.

### `reportTo`

```ts
[observability] errors = { endpoint = "https://…", format = "sentry" | "otlp" }
```

Built-in reporters: the Sentry envelope format and OTLP logs, without personal data (no cookies, no request bodies, IP addresses truncated).

### `Web Vitals`

```ts
<script> added by the client runtime when [observability] rum = true
```

Collects LCP, INP, CLS, FCP and TTFB of real visitors with the browser's PerformanceObserver and sends them with `navigator.sendBeacon` to `/_rt/vitals`, sampled by `rum.sample` (default 0.1).

### `/_rt/vitals`

```ts
POST /_rt/vitals
```

Receives the beacons, aggregates per route into the histograms `rt_web_vitals_*` of 053, and limits payload size and rate.

### `client errors`

```ts
window error and unhandledrejection handlers of the client runtime
```

Island errors are sent to `/_rt/client-errors` with the island id, the message and the stack mapped through the island source maps kept on the server.

### `/_rt/debug/profile`

```ts
GET /_rt/debug/profile?seconds=30
```

A CPU profile of every core in the pprof format, sampled with `perf_event_open` and symbolized with `.rt_lines`; disabled unless `[observability] profiling = true`, and restricted like the other `/_rt/` endpoints.

### `/_rt/debug/heap`

```ts
GET /_rt/debug/heap
```

Per-core heap statistics by type id and the largest retainers, from the collector (011).

### `rt build --analyze`

```ts
rt build --release --analyze
```

Writes `dist/analyze.html`: the size of each section of the executable, of each module of the program, of each island's JavaScript and of each embedded asset, with the change from the previous build.
