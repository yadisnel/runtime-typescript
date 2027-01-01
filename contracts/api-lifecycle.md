# Contract: the executable's life cycle

Hooks of `rt:http`, command-line flags of executables built by rt, and environment variables.

### `onStart`

```ts
function onStart(f: (core: CoreId) => void | Promise<void>): void;
```

Runs `f` on every core after configuration, migrations (core 0) and core initialization, and before the process is ready. The hooks of a core run one after another, in the order of the calls. The first one that throws ends
the process with 1, and its stack goes to the log. A hook that is added when the step has passed does not run.

The sockets listen while the hooks run. A process that starts on its own answers 503 to every request until it is ready,
with `Retry-After: 1`; `/_rt/live` answers 200. One that takes the listeners of another process accepts nothing until it
is ready, because the other one still answers.

A program without a `fetch` runs these hooks too, once its modules are initialized. A `SIGTERM` or a `SIGINT` that comes
while a hook runs ends the process without waiting for it, after the hooks of `onStop`. The same holds for an `await` at the
top level of `src/main.ts`; in a program without a `fetch` its timers no longer count, and what is under way has the time of
`shutdown.drain`.

### `onStop`

```ts
function onStop(f: (core: CoreId) => void | Promise<void>): void;
```

Runs `f` on every core after draining; then database pools close. The hook that was added last runs
first. One that throws does not stop the others: its stack goes to the log, and the process ends with 1. All of them have
the time of `shutdown.drain`, counted from the end of the last request, and what does not end in it counts as an error.

### `onReload`

```ts
function onReload(f: () => void | Promise<void>): void;
```

Runs `f` on every core on `SIGHUP`, after the configuration reload. What it throws goes to the log, and the process
goes on. A `SIGHUP` that comes while the hooks run is not repeated.

### `<app> --rt-info`

```ts
<app> --rt-info
```

Prints the build manifest as JSON and exits.

### `<app> --rt-licenses`

```ts
<app> --rt-licenses
```

Prints the license notices of the runtime and exits.

### `<app> --rt-sbom`

```ts
<app> --rt-sbom
```

Prints the bill of materials, in the JSON of CycloneDX, and exits.

### `<app> --handover`

```ts
<app> --handover <socket-path>
```

Starts by taking the listeners of the process serving at `<socket-path>` for an update without closing
connections. It is the first argument; the program sees the ones after it. The process before goes on until this one is
ready, and also when this one ends before that. Then it drains as on `SIGTERM`, and this one waits at the same path for
the next. This one says `READY=1` when no core of the other accepts connections, or a second later if one is in a long
turn. With nobody at the path the process starts as any other. In a program without a `fetch` the option is one more
of its arguments.

Under systemd the new process says `MAINPID=` before the other one ends, and goes on with the signs of life of
`WatchdogSec`. The unit needs `NotifyAccess=all`, since the new process is not one that systemd started, and its command of
reload leaves it behind:

```ini
[Service]
Type=notify
NotifyAccess=all
ExecStart=/srv/shop/shop --handover /run/shop/handover.sock
ExecReload=/bin/sh -c "/srv/shop/shop --handover /run/shop/handover.sock &"
RuntimeDirectory=shop
```

### `[database]` `migrate`

```toml
[database]
migrate = true
```

A server that imports `rt:sql` applies the files of the folder `migrations/` that its database does not have, before
it listens. Core 0 does it, the others wait for it, and each file is a line in the log. The folder is in the current one, and
the database is the one that `useDatabase` gave without a name. When a migration fails the process ends with 1; one that
takes the listeners of another leaves it as it was. Several processes that start at once run each file once.

### `<app> --check-config`

```ts
<app> --check-config
```

Loads and validates the configuration, prints the result and exits 0 or 78. It is the first argument. Every problem
that it finds goes to the standard error, one in each line, and nothing starts. In a program that defines settings, the
modules run on one core up to its first `defineConfig`, which reads them and ends the process.

### `[shutdown]`

```toml
[shutdown]
delay = "0s"
drain = "30s"
```

`delay` is how long the process goes on taking connections after the first `SIGTERM` or `SIGINT`, while `/_rt/health`
already answers 503. `drain` is how long the requests that were accepted have to end; those that are left are cancelled.
A connection without requests closes one second after the end begins, for its client may be sending one. In a program without
a `fetch` the signal ends the wait for its timers, also for those that repeat, and what is under way has the time of `drain`.

### `RT_* variables`

```ts
RT_CORES, RT_REACTOR, RT_LOG, RT_CONFIG, RT_BACKTRACE, RT_GC_STATS, RT_GC_VERIFY, RT_GC_STRESS, PORT, TZ
```

The environment variables that every executable reads. One that is not set leaves what the last column says.

| Variable | What it sets | Without it |
| --- | --- | --- |
| `RT_CORES` | how many cores run | `server.cores`, or the CPUs that the process may use |
| `RT_REACTOR` | what waits for the system: `io_uring`, `epoll` or `linux-aio` | the first of them that the machine lets |
| `RT_LOG` | the levels of the log | those of `[log]` |
| `RT_CONFIG` | the file of the settings | `rt.config.toml` next to the executable, if it is there |
| `RT_BACKTRACE` | with `full`, the stacks have the calls of the runtime and of the library | only those of the program |
| `RT_GC_STATS` | with `1`, each core writes the figures of its heap when it ends | nothing |
| `RT_GC_VERIFY` | with `1`, each collection checks the heap | no check |
| `RT_GC_STRESS` | with `1`, a development build collects at each allocation | when the heap needs it |
| `PORT` | the port of the server | `server.port` |
| `TZ` | the time zone of `Date` | UTC |
