# Contract: dependency commands

Commands and the dependency specification syntax of `rt.toml`.

### `rt add`

```ts
rt add <spec>… [--dev] [--path <dir>] [--git <url> --tag|--rev|--branch <ref>] [--crate] [--registry <name>]
```

Adds dependencies to `rt.toml`, resolves and updates `rt.lock`. A spec is `name`, `name@^2.1`, `@scope/name@1.4.0`; without a requirement it writes `^` and the highest version. `--dev` writes to `[dev-dependencies]`, `--registry` names a registry of `[registries]`, and `--crate` adds a Rust crate. With `--path` or `--git` the name may be left out: it is that of the package found there. `--crate` with `--path` writes the folder of the crate to `[crates]`, and it takes neither a requirement nor `--dev`. A file that does not resolve afterwards is left as it was. The rest of the text of `rt.toml` does not change. An npm-only name fails with `dep::npm` and the `rt:*` alternative.

### `rt remove`

```ts
rt remove <name>…
```

Removes dependencies and unused lock entries. A name that `rt.toml` does not have is an error of use, and nothing is removed.

### `rt update`

```ts
rt update [<name>…] [--precise <version>]
```

Re-resolves within the requirements of `rt.toml`, all or the named packages and Rust crates, and prints each version that changes. `--precise` takes one name and the exact version for it.

### `rt tree`

```ts
rt tree [--depth <n>] [--invert <name>]
```

Prints the dependency graph with versions and sources. A package whose dependencies were printed above has `(*)`. `--invert` prints the packages that need `<name>`, up to the project.

### `rt outdated`

```ts
rt outdated [--json]
```

Lists packages with newer compatible and newer major versions: the locked version, the highest one that `rt.toml` takes and the highest one of all.

### `rt audit`

```ts
rt audit [--json] [--deny <severity>] [--provenance]
```

Checks locked versions against the registry's advisory database and reports each advisory with severity, range and fixed version; exit 1 at or above `--deny` (default `high`). The advisories of `rt`, which the default registry of the project gives, are compared with the version of `rt` that runs, also in a project without packages. After the advisories comes a line for each crate and each C library of the project, as in `rt check --security`; `--json` has only the advisories. `--provenance` is.

### `rt vendor`

```ts
rt vendor [<dir>]
```

Copies the source of every locked package of a registry or of git into `vendor/`, one folder for each name, and writes `vendor = "vendor"` in `[dependencies.policy]` of `rt.toml`. From then on the build reads those packages from that folder and checks each one against `rt.lock`, with no network. The folder goes in the repository of the project.

### `dependency spec`

```ts
[dependencies]
fechas = "^2.1"
mi-ui = { path = "../mi-ui" }
pagos = { git = "https://…/pagos", tag = "v1.4.0" }
miniaturas = { crate = "0.5" }
```

Section 11.3: registry versions with semver requirements, local paths, git sources pinned by tag, revision or branch, and crates. A table has one of `path`, `git` or `workspace = true`, or `version` with the `registry` that has the package; `version` next to `path` or `git` is a requirement that the package found there meets. The value of `crate` is the version as cargo reads it: `1.4.0` takes from 1.4.0 up to 2.0.0, and commas separate the comparisons. A name is `[a-z][a-z0-9-]*`, with `@scope/` before it when the package belongs to a scope; that of a crate may also have `_`.

A requirement has comparisons separated by spaces, which hold all at once, and `||` between two of them takes what either side takes:

| Written | Takes |
| --- | --- |
| `1.4.0`, `=1.4.0` | that version |
| `1.4`, `1.4.x`, `1`, `*` | every version that starts like that |
| `^2.1` | from 2.1.0 up to the next change of the first number that is not 0 |
| `~2.1.3` | from 2.1.3 up to the next minor version |
| `>=1.2`, `>1.2.3`, `<2`, `<=2.0.0` | what the comparison says |

A version with a pre-release label is chosen only when no other version of the range fits. The highest version that fits is chosen, except that a version in `rt.lock` stays while it fits.

### `dependency diagnostics`

```ts
dep::conflict | dep::not-found | dep::npm | dep::checksum | dep::archive | dep::source | dep::locked
```

| Code | When |
| --- | --- |
| `dep::conflict` | No version of a package fits every requirement; the message has the chain of each one |
| `dep::not-found` | A registry has no package with that name, or no version that fits |
| `dep::npm` | The registry does not have the name, and npm does |
| `dep::checksum` | The content of a package is not that of `rt.lock` |
| `dep::archive` | A package breaks the rules of the archives, or its manifest is not that of the name and the version asked for |
| `dep::source` | A registry or a git repository does not answer, or `--offline` needs something that is not in the cache |
| `dep::locked` | `--locked` was given and `rt.lock` would change |

### `rt.lock` sources

```ts
registry+<address> | git+<address>[?tag=<t>|?rev=<r>|?branch=<b>]#<commit> | path+<folder>
```

The source says what `rt.toml` asked for, so a change of tag there is a change of the lock. The checksum of a registry package is the SHA-256 of its archive, and that of a git package the SHA-256 of its tree: for each file, by the order of the paths, the length of the path in 8 bytes little endian, the path, the length of the content in 8 bytes and the content.

### `package archive`

```ts
<name>-<version>.tar.zst
```

A tar file in the ustar format compressed with zstd (RFC 8878). It holds regular files only, by the order of their paths, with mode 644, owner 0 and time 0, so the same files are always the same bytes. `rt.toml` is at its root. The archive has 20 MiB at most and its files 200 MiB.
