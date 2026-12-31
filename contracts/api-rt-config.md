# Contract: `rt:config`

Exports of `rt:config`.

### `defineConfig`

```ts
function defineConfig<T>(spec: ConfigSpec<T>): ConfigDef<T>;
```

In `src/config.ts` (section 7.2): `T` is an object with a field for each setting, or for an object of settings. A field has
`env` (its variable, by default the path of the field in upper snake case after `APP_`: `database.poolSize` is
`APP_DATABASE_POOL_SIZE`), `default`, `secret` (`***` in the log, in errors and in `/_rt/config`) and `description`. The type of
each field validates its value.

A server reads its settings when its modules are initialized and before it listens, so wrong ones end it with the code 78
before any request. A program that does not serve reads them at the first `config`. With `--check-config` as its first
argument the process reads them here and ends.

### `config`

```ts
function config<T>(): Readonly<T>;
```

The configuration of the process, typed by `src/config.ts`; available on every core, immutable and shared (principle II). The
settings that are wrong are printed in the standard error, a line for each one, and the exit code is 78. One core says it
for all of them.

### `loadConfig`

```ts
function loadConfig<T>(def: ConfigDef<T>, sources?: { env?: HashMap<string, string>; files?: string[] }): Result<T, ValidationError>;
```

Merge order: defaults, then `rt.config.toml` next to the executable (or the file that `RT_CONFIG` names, which has to
exist), then environment variables; every problem listed at once. A program of `rt run` or `rt dev` reads the one beside the
`rt.toml` of its project. The `path` of each issue is the variable of the setting, or the file that cannot be read. A
variable of a list is a JSON array or texts between commas, and one of an object is its JSON. Where the type is a union with
`string`, a variable is a text unless another type of it is written so: `12` is a number for `string | number`. A `Duration`, a date or an
hour of `rt:time` is the string that its `toJSON` writes: `PT1M30S`. A name of the file that is no setting is a warning.

### `onConfigReload`

```ts
function onConfigReload<T>(f: (next: Readonly<T>, previous: Readonly<T>) => void): void;
```

On `SIGHUP` the configuration is reloaded, validated and swapped on every core; an invalid reload is logged and ignored. A
function that throws is logged too, and the other functions and the next reloads go on.

### `env.get`

```ts
function get(name: string): string | undefined;
```

The value of a variable of the environment, which is read once.

### `env.require`

```ts
function require(name: string): string;
```

The same, and an error with the code `ERR_ENV_MISSING` when it is not set.

### `env.all`

```ts
function all(): HashMap<string, string>;
```

A copy; the environment is read once at startup.

### `configJson`

```ts
function configJson(): string;
```

The configuration of the process as JSON, with `"***"` in the place of each secret: what `/_rt/config` answers.

`/_rt/config` is there with `observability.config = true` in `rt.toml`; without it the path is of the program. It answers
`GET` and `HEAD` with `application/json` and `Cache-Control: no-store`, to the addresses of `observability.allow`. Another
method gets 405, another address 403, and a program without `defineConfig` answers 404. After a reload it gives the new
settings.
