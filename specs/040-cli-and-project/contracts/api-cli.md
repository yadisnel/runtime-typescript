# Contract: the `rt` command line

Commands owned by this specification and the project files. The other commands and their owners:

| Command | Specification |
| --- | --- |
| `rt dev` | 041 |
| `rt test`, `rt bench` | 055 |
| `rt add`, `rt remove`, `rt update`, `rt tree`, `rt outdated`, `rt audit` | 059 |
| `rt publish`, `rt yank`, `rt login`, `rt logout` | 061 |
| `rt doc` | 062 |
| `rt fmt`, `rt lint` | 063 |
| `rt lsp` | 064 |
| `rt explain`, `rt fix` | 016 |
| `rt debug` | 017 |
| `rt upgrade` | 058 |
| `rt vendor`, `rt module new` | 059 |
| `rt sql prepare`, `rt sql schema`, `rt sql diff`, `rt sql new` | 036 |
| `rt jobs` | 044 |
| `rt tls status` | 032 |
| `rt font add` | 068 |
| `rt mcp` | 064 |
| `rt migrate` | 070 |
| `rt rtx list`, `rt agents update` | 040 (its own contracts) |


### `rt new`

```ts
rt new <name> [--template minimal|api|fullstack] [--no-git] [--registry <url>]
```

Creates `<name>/` with the structure of section 6.2, `rt.toml`, `rt-env.d.ts`, `tsconfig.json` (003), `.gitignore`, a README, an example route and a test; runs `git init` unless `--no-git` or the folder is inside a git repository. Refuses an existing non-empty folder and a name that `[package] name` does not take (exit 2). `--registry` writes `[registries] default`. When `git` fails, the files stay and the exit code is 3.

### `rt init`

```ts
rt init [--template minimal|api|fullstack]
```

The same in the current folder, without overwriting files and without `git init`; lists what it adds. The name comes from that of the folder.

### `rt check`

```ts
rt check [paths…] [--format text|json|sarif] [--deny-warnings] [--graph] [--watch]
```

Runs parsing, type checking, strict rules and analysis without code generation (section 4.3); writes `.rt/types/` for editors; exit 1 on errors.

It checks the modules that the entry points of 006 reach. With paths, it checks those files and the TypeScript files of those folders, also when no entry point reaches them, and reports only their diagnostics. `--graph` prints the modules in the order they initialize, each with its imports, then those that only give types. A project without `rt.toml`, a manifest with diagnostics or a path that cannot be checked ends with exit code 78.

With `--watch` it checks again after each change of a TypeScript, TOML or JSON file of the project or of a dependency given by its path, and says `waiting for changes` after each check. A manifest with diagnostics is one more check that fails; without `rt.toml` the command ends with exit code 78.

### `rt build`

```ts
rt build [--release] [--target linux-x64|linux-arm64] [--libc musl|gnu] [--cpu <level>] [--strip] [--split-debuginfo] [--out <dir>] [--emit ir|clif|llvm|asm] [--explain <file>[:<line>]] [--timings] [--format text|json|sarif] [--verbose]
```

Builds the executable (013); development builds use Cranelift and release builds LLVM (052); prints the output path and size.

`--emit` writes that form of each module to `.rt/<form>/`, one file for each, prints the paths and links nothing. `--explain`
prints what the compiler decides at a line, or in a whole module, and builds nothing (008 FR-014). `--release` and the
forms `llvm` and `asm` come with 052. `--timings` prints the time of each stage and of each module, and how many
objects came from the cache (018 FR-008).

When nothing that the last build read or wrote has changed, `rt build` prints that the executable is up to date and does
nothing else (018 FR-010).

Two builds of a project at once give one executable after the other: the second waits for the link of the first.

### `rt run`

```ts
rt run <script.ts> [-- args…]
```

Compiles a script with Cranelift and runs it with the arguments after `--`; top-level `await` is allowed (003 FR-017). The
exit code is that of the script.

The script belongs to the project of the nearest `rt.toml`, from its folder up, and imports the packages of that manifest.
Without one it is a program of its own, which imports `rt:*` modules and files. The executable stays in the cache: that
of the project, or `scripts/` in the cache of the user. While nothing that it was made from changes, it runs again without
compiling (018 FR-010).

### `rt clean`

```ts
rt clean [--global]
```

018 FR-006.

### `rt doctor`

```ts
rt doctor
```

Checks the toolchain installation, the kernel version and io_uring availability, the glibc sysroot for `--libc gnu`, Docker and Rust when crates are used (060), and prints each result with a fix. The exit code is 3 when something without which rt does not work is missing; what makes programs slower or leaves out one option is a warning.

### `rt info`

```ts
rt info [--json]
```

Prints the toolchain version, ABI version, targets installed, cache sizes and the project's resolved configuration: each key of `rt.toml` with its value and each absent key whose default is in `contracts/manifest-schema.md`. The values of `database.*url`, `tls.storage_key`, `tls.ca_account_key` and `telemetry.*` print as `(hidden)`, because they may hold a password. Outside a project it prints the toolchain only.

### `rt completions`

```ts
rt completions bash|zsh|fish
```

Prints a completion script.

### `rt help`

```ts
rt help [command]
```

Help of a command; the same as `--help`.

### `rt version`

```ts
rt --version
```

Prints `rt <version> (<commit> <date>) linux-<arch>`.

### `rt.toml`

```ts
[package] name, version, rt, description, license, repository, authors, edition
[server] port, hostname, cores, pin, steer, memory_per_core, task_quota, stall_threshold
[limits] body, headers, header_count, request_timeout, header_timeout, idle_timeout, h2_streams
[build] inline_max, embed, cpu, deny_warnings, assets
[database] url, [database.<name>] url
[log] level, format, output, redact
[i18n] locales, default
[comptime] read, timeout, memory
[observability] health, live, metrics, allow
[gc] heap_growth, min_threshold, slice, arena_block
[blocking] threads, queue
[features] rtx
[dependencies], [dev-dependencies], [registries], [crates]
```

The manifest schema of `contracts/manifest-schema.md`, validated by `rt` with a diagnostic per wrong key (`project::manifest`).

### `rt.lock`

```ts
version = 1
[[package]] name, version, source, checksum, dependencies
[[crate]] name, version, checksum
```

`version` is that of the format, and a file of a later format is refused. `source` is `registry+<address>`, `git+<address>#<commit>` or `path+<folder>`, `checksum` is `sha256:` with 64 digits, absent for a path, and `dependencies` has names. The packages, the crates and the dependencies are in order. A wrong file is `project::lock`. Written by the resolver (059); never edited by hand; `rt build --locked` fails when it would change.

### `rt-env.d.ts`

```ts
(003 contracts/api-rt-env.md)
```

Regenerated when the toolchain version changes.

### `AGENTS.md`

```ts
AGENTS.md with a block between <!-- rt:agents:start --> and <!-- rt:agents:end -->
```

Agent instructions of the project; the marked block is owned by `rt` and refreshed by `rt agents update`.

### `rt agents update`

```ts
rt agents update
```

Refreshes the marked blocks of `AGENTS.md` and `CLAUDE.md` and the `.mcp.json` entry, and lists the files it changed. A file without the block gets it at the end, and one that does not exist is written. A start mark without its end, or a `.mcp.json` that is not an object, leaves that file as it is and ends with exit code 1.
