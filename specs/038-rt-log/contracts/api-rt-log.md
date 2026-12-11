# Contract: `rt:log`

Exports of `rt:log`.

### `log`

```ts
const log: Logger;
```

The root logger; level from `RT_LOG` (`trace`, `debug`, `info`, `warn`, `error`, `off`, also per module like `info,rt:sql=debug`), `info` by default.

### `Logger.prototype.trace`

```ts
trace(message: string, fields?: LogFields): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Logger.prototype.debug`

```ts
debug(message: string, fields?: LogFields): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Logger.prototype.info`

```ts
info(message: string, fields?: LogFields): void;
```

Fields are typed values serialized by generated encoders; disabled levels cost one branch.

### `Logger.prototype.warn`

```ts
warn(message: string, fields?: LogFields): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Logger.prototype.error`

```ts
error(message: string, fields?: LogFields): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Logger.prototype.fatal`

```ts
fatal(message: string, fields?: LogFields): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Logger.prototype.child`

```ts
child(fields: LogFields, options?: { module?: string }): Logger;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Logger.prototype.enabled`

```ts
enabled(level: LogLevel): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Logger.prototype.withLevel`

```ts
withLevel(level: LogLevel): Logger;
```

Behaviour as described; errors carry the stable codes of this specification.

### `logger`

```ts
function logger(module: string): Logger;
```

A named logger for per-module levels.

### `configureLog`

```ts
function configureLog(options: { format?: "json" | "text" | "pretty"; level?: string; output?: "stdout" | "stderr" | { file: string; rotate?: { maxBytes?: i64; keep?: i32 } }; redact?: string[]; sample?: Record<LogLevel, f64>; includeSource?: boolean }): void;
```

Called in `src/main.ts` or set in `rt.toml` `[log]`; `pretty` is the default under `rt dev`, `json` in release builds; `redact` masks fields by name (`password`, `token`, `authorization`, `cookie`, `secret` by default).

### `LogLevel`

```ts
type LogLevel = "trace" | "debug" | "info" | "warn" | "error" | "fatal";
```

Behaviour as described; errors carry the stable codes of this specification.

### `LogFields`

```ts
type LogFields = { readonly [k: string]: LogValue } | object;
```

An object literal of loggable values; `Error` values are logged with message, code, stack and cause.
