# Contract: workspaces and module boundaries

Manifest keys, commands and diagnostics.

### `[workspace]`

```ts
[workspace]
members = ["modules/*", "apps/*"]
exclude = ["modules/legacy"]
default-members = ["apps/shop"]
```

In the root `rt.toml`: the packages of the workspace. Members share one `rt.lock`, one `.rt/cache/`, one `rt-env.d.ts` and one `tsconfig.json` with a project reference per member.

### `[workspace.dependencies]`

```ts
[workspace.dependencies]
fechas = "^2.1"
```

Versions declared once; a member writes `fechas = { workspace = true }` and gets that requirement.

### `workspace member reference`

```ts
"@shop/catalog" = { workspace = true }
```

A member depends on another by name; resolution finds it in the workspace without a version or a path.

### `exports`

```ts
[package.exports]
"." = "src/mod.ts"
"./testing" = "src/testing.ts"
```

The public entry points of a package. Importing any other file of the package from outside is `module::not-exported`; without `exports`, the default is `"." = "src/mod.ts"`.

### `internal visibility`

```ts
/** @internal */ export function …
```

An export marked `@internal` is visible inside its package only, even when its file is an entry point (`module::internal`).

### `[boundaries]`

```ts
[boundaries]
layers = [
  { name = "domain", path = "src/domain/**" },
  { name = "application", path = "src/application/**" },
  { name = "infrastructure", path = "src/infrastructure/**" },
]
rules = [
  { from = "domain", allow = ["domain", "rt:collections", "rt:num", "rt:result", "rt:time", "@shop/shared-kernel"] },
  { from = "application", allow = ["domain", "application", "rt:result", "@shop/shared-kernel"] },
  { from = "infrastructure", deny = ["rt:ui"] },
]
```

Layers of a package and what each may import (`allow`, an allow-list, or `deny`, a deny-list); patterns may name layers, `rt:*` modules, packages and `crate:*`. An import against a rule is `module::boundary`, with the importing layer, the imported target and the rule.

### `[workspace.boundaries]`

```ts
[workspace.boundaries]
rules = [
  { from = "@shop/catalog", deny = ["@shop/orders", "@shop/payments"] },
  { from = "modules/*", deny = ["apps/*"] },
]
```

Rules between packages of the workspace, with the same syntax.

### `module cycles`

```ts
[workspace] allow_cycles = false
```

Two workspace packages that import each other, directly or through others, are `module::package-cycle` with the cycle printed; module cycles inside one package stay allowed (006).

### `rt tree --modules`

```ts
rt tree --modules [--layers] [--format text|dot|json]
```

The graph of workspace packages, and with `--layers` the graph of layers per package with the number of imports on each edge.

### `rt check --boundaries`

```ts
rt check --boundaries [--format text|json|sarif]
```

Runs only the export, internal, boundary and cycle checks; fast enough for a pre-commit hook.

### `rt module new`

```ts
rt module new <name> [--template hexagonal|plain] [--into modules/]
```

Creates a member package with `rt.toml`, `exports`, the layers of the template (`domain`, `application`, `infrastructure`, `src/mod.ts`, `src/testing.ts`) and its `[boundaries]`, and adds it to `[workspace] members`.

### `workspace commands`

```ts
rt build -p <member> | --workspace; rt test -p <member> | --workspace | --affected <git-ref>
```

Commands act on the current member by default, on one member with `-p`, on all with `--workspace`; `--affected` runs the tests of the members changed since a git reference and of the members that depend on them.

### `module::not-exported`

```ts
diagnostic
```

`error[module::not-exported]: "@shop/catalog/src/infrastructure/sql.ts" is not an export of @shop/catalog`, with the exports listed and the nearest one suggested.

### `module::internal`

```ts
diagnostic
```

An `@internal` export used outside its package.

### `module::boundary`

```ts
diagnostic
```

`error[module::boundary]: domain may not import rt:sql`, pointing at the import, with the rule that forbids it and its location in `rt.toml`.

### `module::package-cycle`

```ts
diagnostic
```

The cycle of workspace packages, each edge with one import that creates it.
