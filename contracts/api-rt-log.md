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

Writes an entry at the level `trace`, unless the level of the logger is higher. The entry is in the buffer of the core when
the call returns.

### `Logger.prototype.debug`

```ts
debug(message: string, fields?: LogFields): void;
```

The same at the level `debug`.

### `Logger.prototype.info`

```ts
info(message: string, fields?: LogFields): void;
```

Fields are typed values serialized by generated encoders; disabled levels cost one branch.

### `Logger.prototype.warn`

```ts
warn(message: string, fields?: LogFields): void;
```

The same at the level `warn`.

### `Logger.prototype.error`

```ts
error(message: string, fields?: LogFields): void;
```

The same at the level `error`.

### `Logger.prototype.fatal`

```ts
fatal(message: string, fields?: LogFields): void;
```

Writes the entry and every one before it, those of the other cores included, and ends the process with the exit code 1. It
ends too when the level is `off`, without an entry.

### `Logger.prototype.child`

```ts
child(fields: LogFields, options?: { module?: string }): Logger;
```

A logger whose entries also have `fields`, as they are now. A field of the call wins over one of the logger with the same
name. With `module` it has the name and the level of that module.

### `Logger.prototype.enabled`

```ts
enabled(level: LogLevel): boolean;
```

Whether an entry at `level` would be written.

### `Logger.prototype.withLevel`

```ts
withLevel(level: LogLevel): Logger;
```

The same logger with a level of its own, which `configureLog` does not change.

### `logger`

```ts
function logger(module: string): Logger;
```

A logger for the module `module`, whose name goes in its entries. Its level is that of the longest name of the levels that is
`module` or a folder of it: `rt:sql=debug` is also for `rt:sql/pool`. The entries of `log` have the module `app`.

### `configureLog`

```ts
function configureLog(options: { format?: "json" | "text" | "pretty"; level?: string; output?: "stdout" | "stderr" | { file: string; rotate?: { maxBytes?: i64; keep?: i32 } }; redact?: string[]; sample?: Record<LogLevel, f64>; includeSource?: boolean }): void;
```

Called in `src/main.ts`, which each core runs. An option that is not given stays as it was, and nothing changes when one is
wrong. `RT_LOG` wins over `level`, and the options win over the table `[log]` of `rt.toml`.

- `format` is `json` unless the options or `rt.toml` say another one. `text` has the time, the level, the module, the
  message and the fields as `name=value`. `pretty` has colours and the stacks of the errors in lines of their own, and is
  the one that a development build has at first. In both, the signs that a terminal takes as orders are written as `\u009b`.
- `level` has a level, `off`, or several parts with commas: `info,rt:sql=debug`. Another word is a `TypeError` with code
  `ERR_LOG_LEVEL`.
- `output` is `stdout` at first. A file is made if it is not there and grows from its end. With `rotate` it is replaced
  before it passes `maxBytes` (100 MiB), and `keep` (5) of the old ones stay, `app.log.1` the last one. A file that does
  not open is an `Error` with code `ERR_LOG_OUTPUT`, and a number out of range a `RangeError` with code `ERR_OUT_OF_RANGE`.
- `redact` adds names to `password`, `token`, `authorization`, `cookie` and `secret`. A field with one of them, in any case
  and at any depth, is written as `"[redacted]"`. The settings that `rt:config` has as secrets are `***` in every
  text of an entry; one of less than four letters, only where it is the whole text.
- `sample` is the part of the entries of each level that is written, from 0 to 1. `fatal` is always written.
- `includeSource` adds `source`, the file and the line of the call.

`format`, `level`, `redact` and `sample` also change the entries that the runtime writes itself, as the line of each
request, on the core that calls. The modules of a program start on every core, so a call there changes all of them.

### `LogLevel`

```ts
type LogLevel = "trace" | "debug" | "info" | "warn" | "error" | "fatal";
```

From the least to the most serious one.

### `LogFields`

```ts
type LogFields = object;
```

An object literal of loggable values. `Error` values are logged with name, message, code, stack and cause, and an
`AggregateError` with its `errors` too. An object with `toJSON`, such as a `URL` or a `decimal`, is what that gives, and a
regular expression is its text. A property whose getter throws is a text with its error. A field that is
`undefined` is left out, a `bigint` is a number with all its digits, and `NaN` and the infinities are texts. A `Map` is
written as an object and a `Set` as a list. An object that holds itself is `"[cycle]"`, bytes are `"[3 bytes]"`, and
under 16 levels of objects there is `"[...]"`. A field with a name of the entry, such as `msg`, is written with `_` after it.
