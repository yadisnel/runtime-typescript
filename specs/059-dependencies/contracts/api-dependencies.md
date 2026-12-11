# Contract: dependency commands

Commands and the dependency specification syntax of `rt.toml`.

### `rt add`

```ts
rt add <spec>… [--dev] [--path <dir>] [--git <url> --tag|--rev|--branch <ref>] [--crate] [--registry <name>]
```

Adds dependencies to `rt.toml`, resolves and updates `rt.lock`. A spec is `name`, `name@^2.1`, `@scope/name@1.4.0`; `--crate` adds a Rust crate (060). An npm-only name fails with `dep::npm` and the `rt:*` alternative (006).

### `rt remove`

```ts
rt remove <name>…
```

Removes dependencies and unused lock entries.

### `rt update`

```ts
rt update [<name>…] [--precise <version>]
```

Re-resolves within the requirements of `rt.toml`, all or the named packages.

### `rt tree`

```ts
rt tree [--depth <n>] [--invert <name>]
```

Prints the dependency graph with versions and sources.

### `rt outdated`

```ts
rt outdated [--json]
```

Lists packages with newer compatible and newer major versions.

### `rt audit`

```ts
rt audit [--json] [--deny <severity>]
```

Checks locked versions against the registry's advisory database (061) and reports each advisory with severity, range and fixed version; exit 1 at or above `--deny` (default `high`).

### `rt vendor`

```ts
rt vendor [<dir>]
```

Copies every rt package dependency's source into `.rt/vendor/` and writes the source replacement in `rt.toml` for offline builds (rt packages of the user's project, not crates of the toolchain).

### `dependency spec`

```ts
[dependencies]
fechas = "^2.1"
mi-ui = { path = "../mi-ui" }
pagos = { git = "https://…/pagos", tag = "v1.4.0" }
miniaturas = { crate = "0.5" }
```

Section 11.3: registry versions with semver requirements, local paths, git sources pinned by tag, revision or branch, and crates (060).
