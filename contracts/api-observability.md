# Contract: `rt:metrics`, `rt:trace` and endpoints

Exports of `rt:metrics` and `rt:trace` and the built-in endpoints.

### `metrics.counter`

```ts
function counter(name: string, help: string, options?: { labels?: readonly string[] }): Counter;
```

Per-core values summed at export; label sets declared up front.

A name that is already there with the same kind, labels and buckets is the same metric. Another one with that name, a name
or a label that Prometheus does not take, and a use with other labels than the declared ones are a `TypeError` with code
`ERR_METRIC`.

### `metrics.gauge`

```ts
function gauge(name: string, help: string, options?: { labels?: readonly string[]; aggregate?: "sum" | "max" | "min" }): Gauge;
```

`aggregate` says how the values of the cores become one: their sum at first. A core that did not set the gauge does not
count.

### `metrics.histogram`

```ts
function histogram(name: string, help: string, options?: { labels?: readonly string[]; buckets?: readonly f64[] }): Histogram;
```

Per-core HDR-style buckets merged at export; default buckets for latencies from 100 µs to 60 s.

### `Counter.prototype.inc`

```ts
inc(by?: i64, labels?: HashMap<string, string>): void;
```

A per-core add, no atomics. It adds 1 when `by` is not given. A `by` under 0 is a `RangeError` with code
`ERR_OUT_OF_RANGE`.

### `Gauge.prototype.set`

```ts
set(v: f64, labels?: HashMap<string, string>): void;
```

The value on this core from then on.

### `Histogram.prototype.observe`

```ts
observe(v: f64, labels?: HashMap<string, string>): void;
```

Adds `v` to the first bucket whose limit is not under it.

### `Histogram.prototype.time`

```ts
time<T>(f: () => Promise<T>, labels?: HashMap<string, string>): Promise<T>;
```

Runs `f` and observes the seconds until its promise is settled, also when it is rejected.

### `metrics.collect`

```ts
function collect(): Promise<string>;
```

The Prometheus text exposition (version 0.0.4) gathered from every core with `mapCores`.

### The span of a request

Each request that a server answers has a span of the kind `server`, and its code, what it waits for and the work of
`ctx.waitUntil` are inside. The parent is the one of its `traceparent`. The name is the method with the pattern of the route,
as `GET /users/:id`, and the attributes are those of OpenTelemetry for HTTP: `http.request.method`, `url.path`, `url.scheme`,
`server.address`, `server.port`, `http.route`, `http.response.status_code` and `error.type`. An error that ends the
request with a status of 500 or more is an event of the span, and any answer with one marks the span as failed. A method that
is not of RFC 9110 nor RFC 5789 is `_OTHER`, with its text in `http.request.method_original` and `HTTP` in the name. The query
and the address of the client are not in it.

An application has these spans without an import of `rt:trace`, and none of them while no collector gets the spans. The
`traceparent` and the `tracestate` of a request then go as they came in what its code asks of others, so the trace does not
end there. With `observability.traces = false` it does not have the module either. A query of `rt:sql`, a command of `rt:redis` or of `rt:nats`
and a request of `httpClient` have a span of the kind `client` inside the current one. When one fails, `error.type` is the
code of the error, or its name when it has none; for `httpClient` an answer with a status of 400 or more fails too.

### `trace.span`

```ts
function span<T>(name: string, f: (span: Span) => Promise<T>, options?: { kind?: "internal" | "server" | "client" | "producer" | "consumer"; attributes?: HashMap<string, string | i64 | f64 | boolean> }): Promise<T>;
```

OpenTelemetry span, child of the current span; propagated across `await` by the core's task context.

### `Span.prototype.setAttribute`

```ts
setAttribute(k: string, v: string | i64 | f64 | boolean): void;
```

Sets an attribute, over the one with the same key. A number without a fraction is an integer for the collector. On a span
that is not sampled this and the next two do nothing.

### `Span.prototype.addEvent`

```ts
addEvent(name: string, attributes?: HashMap<string, string | i64 | f64 | boolean>): void;
```

Adds something that happens now in the span.

### `Span.prototype.recordError`

```ts
recordError(e: Error): void;
```

Adds the event `exception` with the type, the message and the stack of the error, and marks the span as failed. `trace.span`
does it with the error that ends its function, which it throws again.

### `trace.current`

```ts
function current(): Span | undefined;
```

The span of the running code, also after an `await` and in a timer, or `undefined` outside every span.

### `trace.inject`

```ts
function inject(headers: Headers): void;
```

W3C `traceparent` and `tracestate`.

### `trace.extract`

```ts
function extract(headers: Headers): SpanContext | undefined;
```

What `traceparent` and `tracestate` say, or `undefined` when the first one is not there or is wrong (W3C Trace Context).
`SpanContext` has `traceId`, `spanId`, `isSampled` and `state`.

### `configureTelemetry`

```ts
function configureTelemetry(options: { serviceName?: string; otlpEndpoint?: string; protocol?: "http/protobuf" | "http/json"; sampler?: { ratio: f64 } | "always" | "never" | "parent"; resource?: HashMap<string, string>; exportInterval?: Duration }): void;
```

Called in `src/main.ts`, which each core runs. Without it the traces are as the environment and `[telemetry]` of `rt.toml`
say. For each option the variable of the environment goes first, then the option, and then `rt.toml`. What cannot be used is a
`TypeError` with code `ERR_TELEMETRY`, and a `ratio` out of range a `RangeError` with code `ERR_OUT_OF_RANGE`.

- `serviceName` is `unknown_service` when nothing says it (`OTEL_SERVICE_NAME`, or `service.name` in
  `OTEL_RESOURCE_ATTRIBUTES`, and `telemetry.service_name`).
- `otlpEndpoint` is the URL of the collector, to which `/v1/traces` is added (`OTEL_EXPORTER_OTLP_ENDPOINT`,
  `telemetry.otlp_endpoint`); `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` is used as it is. Without one no span is exported, though
  `trace.inject` works. `OTEL_SDK_DISABLED=true` and `OTEL_TRACES_EXPORTER=none` turn the export off.
- `protocol` is `http/protobuf` at first (`OTEL_EXPORTER_OTLP_PROTOCOL`, `telemetry.protocol`).
- `sampler` is `parent` at first: a span does as its parent, and one without a parent is kept. `{ ratio }` keeps that part of
  the traces without a parent (`OTEL_TRACES_SAMPLER` with `OTEL_TRACES_SAMPLER_ARG`, `telemetry.sampler`).
- `resource` has attributes of the program (`OTEL_RESOURCE_ATTRIBUTES`, whose values win). `service.version` is `package.version`
  when nothing else says it.
- `exportInterval` is 5 seconds at first (`OTEL_BSP_SCHEDULE_DELAY`, `telemetry.export_interval`).

The headers of the requests come only from `OTEL_EXPORTER_OTLP_HEADERS`, as they may have a key. Each core keeps up to 2048
spans that ended, and one thread sends them, 512 in each request, when the interval ends or a core has 1024. A collector that
does not answer, or that answers 429, 502, 503 or 504, gets the request up to 5 times, after the wait of `Retry-After` or one
that doubles from a second. The spans that find a full buffer, those that no collector takes and those that one says that it
rejected are in `rt_spans_dropped_total`, and a line of the standard error says how many at most once per minute. When the
program ends it sends what is left, once.

### `/_rt/metrics`

```ts
GET /_rt/metrics
```

Text format 0.0.4 of Prometheus with the built-in metrics and those of the program, of all its cores. An application
has it without an import of `rt:metrics`. With `observability.metrics = false` it has neither the path nor the module.

### `/_rt/health`

```ts
GET /_rt/health
```

200 with the text `ready`; 503 with `starting` before it, and with `stopping` from the start of the shutdown. The server answers this path and
`/_rt/live` without the program, to GET and HEAD. A client that is not in `observability.allow` gets a 403 on the
three paths. With `server.trust_proxy`, the client is the one that the proxy says.

### `/_rt/live`

```ts
GET /_rt/live
```

200 with the text `alive` while the process is alive.
