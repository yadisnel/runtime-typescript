# Contract: `rt:config`

Exports of `rt:config`.

### `defineConfig`

```ts
function defineConfig<T>(spec: ConfigSpec<T>): ConfigDef<T>;
```

In `src/config.ts` (section 7.2): each field of `T` with `env` (variable name, default the field path in upper snake case with the `APP_` prefix), `default`, `secret` (masked in logs and in `/_rt/config`), `description`. The type of each field validates its value (048).

### `config`

```ts
function config<T>(): Readonly<T>;
```

The loaded configuration, typed by `src/config.ts`; available on every core, immutable and shared (principle II).

### `loadConfig`

```ts
function loadConfig<T>(def: ConfigDef<T>, sources?: { env?: HashMap<string, string>; files?: string[] }): Result<T, ValidationError>;
```

Merge order: defaults, then `rt.config.toml` next to the executable (or `RT_CONFIG`), then environment variables; every problem listed at once.

### `onConfigReload`

```ts
function onConfigReload<T>(f: (next: Readonly<T>, previous: Readonly<T>) => void): void;
```

On `SIGHUP` the configuration is reloaded, validated and swapped on every core; an invalid reload is logged and ignored.

### `env.get`

```ts
function get(name: string): string | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `env.require`

```ts
function require(name: string): string;
```

`ERR_ENV_MISSING`.

### `env.all`

```ts
function all(): HashMap<string, string>;
```

A copy; the environment is read once at startup.
