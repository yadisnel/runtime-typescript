# Contract: `rt:metrics`, `rt:trace` and endpoints

Exports of `rt:metrics` and `rt:trace` and the built-in endpoints.

### `metrics.counter`

```ts
function counter(name: string, help: string, options?: { labels?: readonly string[] }): Counter;
```

Per-core values summed at export; label sets declared up front.

### `metrics.gauge`

```ts
function gauge(name: string, help: string, options?: { labels?: readonly string[]; aggregate?: "sum" | "max" | "min" }): Gauge;
```

Behaviour as described; errors carry the stable codes of this specification.

### `metrics.histogram`

```ts
function histogram(name: string, help: string, options?: { labels?: readonly string[]; buckets?: readonly f64[] }): Histogram;
```

Per-core HDR-style buckets merged at export; default buckets for latencies from 100 µs to 60 s.

### `Counter.prototype.inc`

```ts
inc(by?: i64, labels?: HashMap<string, string>): void;
```

A per-core add, no atomics.

### `Gauge.prototype.set`

```ts
set(v: f64, labels?: HashMap<string, string>): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Histogram.prototype.observe`

```ts
observe(v: f64, labels?: HashMap<string, string>): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Histogram.prototype.time`

```ts
time<T>(f: () => Promise<T>, labels?: HashMap<string, string>): Promise<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `metrics.collect`

```ts
function collect(): Promise<string>;
```

The Prometheus text exposition (version 0.0.4) gathered from every core with `mapCores`.

### `trace.span`

```ts
function span<T>(name: string, f: (span: Span) => Promise<T>, options?: { kind?: "internal" | "server" | "client" | "producer" | "consumer"; attributes?: HashMap<string, string | i64 | f64 | boolean> }): Promise<T>;
```

OpenTelemetry span, child of the current span; propagated across `await` by the core's task context.

### `Span.prototype.setAttribute`

```ts
setAttribute(k: string, v: string | i64 | f64 | boolean): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Span.prototype.addEvent`

```ts
addEvent(name: string, attributes?: HashMap<string, string | i64 | f64 | boolean>): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Span.prototype.recordError`

```ts
recordError(e: Error): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `trace.current`

```ts
function current(): Span | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `trace.inject`

```ts
function inject(headers: Headers): void;
```

W3C `traceparent` and `tracestate`.

### `trace.extract`

```ts
function extract(headers: Headers): SpanContext | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `configureTelemetry`

```ts
function configureTelemetry(options: { serviceName?: string; otlpEndpoint?: string; protocol?: "http/protobuf" | "http/json"; sampler?: { ratio: f64 } | "always" | "never" | "parent"; resource?: HashMap<string, string>; exportInterval?: Duration }): void;
```

Also from `[telemetry]` in `rt.toml` and the standard `OTEL_*` variables.

### `/_rt/metrics`

```ts
GET /_rt/metrics
```

Prometheus exposition of built-in and user metrics (D-037).

### `/_rt/health`

```ts
GET /_rt/health
```

200 when ready, 503 from the start of shutdown (D-037).

### `/_rt/live`

```ts
GET /_rt/live
```

200 while alive.
