# Contract: production insights

Hooks, configuration, endpoints and the analyze report.

### `onRequestError`

```ts
function onRequestError(f: (error: Error, request: { method: string; path: string; route: string; traceId: string }, ctx: { kind: "page" | "endpoint" | "function" | "middleware" | "island"; island?: string }) => void | Promise<void>): void;
```

Calls `f` for each error that nobody catches, once the error has gone to the log and the client has its answer. Every
call of `onRequestError` adds an `f`, and what one throws goes to the log.

- The errors are those that a handler or a middleware throws, those of `ctx.waitUntil` and of the body of an answer, and those
  of a promise that nobody awaits. An `HttpError` below 500 is an answer.
- `path` has no query, and `route` is the pattern, or an empty text for a path without a route.
- `kind` is `"middleware"` while the middleware runs.
- `kind` is `"island"` for an error of the browser, whose `island` is the id of the island (`client errors`).
- A promise that nobody awaits has the kind `"endpoint"`. When it is of no request, as one of a timer of the program, the
  texts of `request` are empty. Up to 1,000 of them wait for `f`.

### `reportTo`

```ts
[observability] errors = { endpoint = "https://…", format = "sentry" | "otlp" }
```

The errors of `onRequestError` go to a tracker, without a line in the program.

- With `sentry`, which is the format when none is given, `endpoint` is the DSN of a project, and each error is an envelope.
- With `otlp` each error is a line of a log, and `/v1/logs` is added to `endpoint`. The headers are those of
  `OTEL_EXPORTER_OTLP_LOGS_HEADERS`, and the protocol is the one of the traces, or `OTEL_EXPORTER_OTLP_LOGS_PROTOCOL`.

A report has the stack with the names and the messages of the errors, the method, the path, the route, the trace and the
kind; the name and the version of the program, and `deployment.environment.name` of `OTEL_RESOURCE_ATTRIBUTES`. It has no
header, cookie, query or body, and the address of the client loses all but its first 24 bits, or 48 when it is of IPv6. The
messages go as the program wrote them. A thread sends the reports, up to 1,000 of which wait in each
core, with the attempts of the spans. Those that are lost are in `rt_error_reports_dropped_total`, and a line of the
standard error says how many at most once per minute.

### `Web Vitals`

```ts
[observability] rum = true | { sample = 0.1 }
```

The client runtime measures LCP, INP, CLS, FCP and TTFB of real visitors with the `PerformanceObserver` of the browser and
sends them with `navigator.sendBeacon` to `/_rt/vitals`. `sample` is the part of the pages that do it, 0.1 when the setting
does not say it.

The numbers follow the definitions of web.dev. A page sends one beacon, the first time that it is hidden or left: each number
is the one of that moment, so a visitor counts once in each histogram. What the browser does not measure is not sent. A page that
began hidden has no LCP and no FCP, and the times of one that was prerendered count from its activation.

The pages with an island or a `Link` do it, because the others load no script. The addresses have `routing.base_path`, and
the runtime of a program without the setting has none of this code.

### `/_rt/vitals`

```ts
POST /_rt/vitals
```

Takes the beacon of a page, a JSON text with `path` and the numbers that the browser has: `lcp`, `inp`, `fcp` and `ttfb` in
milliseconds, and `cls`. They go to the histograms `rt_web_vitals_*` with the pattern of the route of `path`, or an empty
one when no route has it, so no client makes a series.

The answer is a 204. A beacon of more than 4 KiB gets a 413, one with another form or with a number out of its range (ten minutes,
or 1000 for `cls`) a 400, another method a 405, and a client that sends more than 60 in a minute a 429. The path is of the
router of `src/routes/`, and no middleware of the program runs for it.

### `client errors`

```ts
window error and unhandledrejection handlers of the client runtime
```

Island errors are sent to `/_rt/client-errors` with the island id, the message and the stack mapped through the island source maps kept on the server.

The island is the one whose component, effect or listener of `on…` failed: its `name`, or the name of its component. An error
of the page that no island threw, and a promise that nobody handles, have an empty one. A page sends each error once, and 10 of
them at most.

A program with `[observability.errors]` has them. The body is a JSON text with `path`, `island`, `name`, `message` and
`stack`, and the answers are those of `/_rt/vitals`, with 16 KiB for a body and 30 of them in a minute for each client. The
error goes to `onRequestError` and to the tracker with the kind `"island"`, the path and the route of the page, and the method
`GET`. The stacks of Chromium, Firefox and Safari get the form of those of rt, and the files of their frames lose the query.

### `/_rt/debug/profile`

```ts
GET /_rt/debug/profile?seconds=30
```

What every core does with its CPU, in the gzip format of `pprof`, for a program with `[observability] profiling = true`. Without
it the path is of the program. `observability.allow` says who may ask, as for the other paths.

`perf_event_open` takes 99 samples of each second that a core uses its CPU outside the kernel, and `.rt_lines` gives the
functions, the files and the lines. The code of the runtime is `<native>`, and the label `core` has the number of the core.
`seconds` goes from 1 to 300, and is 30 at first; another value gets a 400. There is one profile at a time, and who asks for
a second one gets a 409. A kernel or a container that does not allow the samples makes a 503 with the reason.

### `/_rt/debug/heap`

```ts
GET /_rt/debug/heap
```

What the heap of each core holds, in JSON, for the same programs and the same addresses as the profile.

```json
{"cores":[{"core":0,"limit":268435456,"objects":3,"bytes":96,
  "types":[{"id":300,"name":"Order{ptr,f64}","objects":2,"bytes":64},{"id":4,"name":"string","objects":1,"bytes":32}],
  "retainers":[{"id":300,"name":"Order{ptr,f64}","bytes":32,"retained":96}]}]}
```

`types` has every type with live objects, the one with the most bytes first. `retainers` has the 20 objects that keep the
most memory alive: `retained` is what the collector would free if nothing held the object. A type without a name is one of
the runtime.

Each core runs a major collection and counts its objects, and answers no request meanwhile. The search of the
retainers takes memory in proportion to the objects. `retainers` is `null` when it needs more than half of what is left
to the core.

### `rt build --analyze`

```ts
rt build --analyze
```

Writes `analyze.html` in the folder of the results, a page that needs no other file. It has the size of the executable, of
each of its sections, of each module and each library of the runtime, and of each file that the program serves, with the
JavaScript of the islands. The size of a module does not count the functions that nothing calls, which the link leaves out,
nor the strings that several modules share.

Each size has its change from the build before, which is the last one for the same machine whose sizes were others. rt
keeps the sizes of every build in the cache of the project, so the first `--analyze` has something to compare with.
