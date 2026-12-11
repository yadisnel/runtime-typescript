# Contract: the executable's life cycle

Hooks of `rt:http`, command-line flags of executables built by rt, and environment variables.

### `onStart`

```ts
function onStart(f: (core: CoreId) => void | Promise<void>): void;
```

Runs on every core after configuration, migrations (core 0) and core initialization, before listening sockets accept (section 7.3, step 5).

### `onStop`

```ts
function onStop(f: (core: CoreId) => void | Promise<void>): void;
```

Runs on every core after draining (section 7.5, step 4); then database pools close.

### `onReload`

```ts
function onReload(f: () => void | Promise<void>): void;
```

Runs on `SIGHUP` after the configuration reload (039).

### `<app> --rt-info`

```ts
<app> --rt-info
```

Prints the build manifest (013) as JSON and exits.

### `<app> --rt-licenses`

```ts
<app> --rt-licenses
```

Prints the license notices of the runtime (D-015) and exits.

### `<app> --handover`

```ts
<app> --handover <socket-path>
```

Starts by taking the listeners of the process serving at `<socket-path>` (D-022) for an update without closing connections.

### `<app> --check-config`

```ts
<app> --check-config
```

Loads and validates the configuration (039), prints the result and exits 0 or 78.

### `RT_* variables`

```ts
RT_CORES, RT_REACTOR, RT_LOG, RT_CONFIG, RT_BACKTRACE, RT_GC_VERIFY, RT_GC_STRESS, PORT, TZ
```

The environment variables the executable reads, each documented with its default.
