# Data model: 006 Parser and module graph

## Module

| Field | Type | Rule |
| --- | --- | --- |
| id | u32 | Dense index in the graph |
| path | path | Canonical, relative to its root (project, toolchain, dependency) |
| root | `project` \| `std` \| `dependency(<name>@<version>)` \| `crate(<name>)` | |
| kind | `source` \| `asset` \| `json` \| `declaration` | |
| entry | none or `main` \| `page` \| `endpoint` \| `middleware` \| `layout` \| `config` \| `test` \| `server-functions` \| `export` | |
| route | pattern or none | `contracts/routes.md` |
| server_only | bool | `*.server.ts` |
| imports | list of (specifier, span, target id, kind `value` \| `type`, JSON attribute) | Static imports, re-exports with a source and `import("…")` types (kind `type`), in file order; `import()` calls of island code join with 043 T005 (D-059) |
| hash | 32 bytes | FR-014 |

## Graph

Modules in topological post-order over value imports (initialization order; a module that only type imports reach is
in the graph and not in the order), the list of strongly connected components for cycles, the list of entry points and
the diagnostics, each with its module and span.

## Resolution context

What the driver gives `rtc-resolve` (it reads `rt.toml` and finds the dependencies, 040 and 059):

| Field | Type | Rule |
| --- | --- | --- |
| project | path | The project's folder |
| toolchain | path | The toolchain's folder, holding `std/` |
| rtx | bool | `[features] rtx` |
| dependencies | map of name to (folder, exports) | `exports` maps `.` and `./<path>` to a file of the folder; by default `"." = "src/mod.ts"` |
| crates | set of names | `[crates]` |

Files are read through the `SourceProvider` trait: the bytes of a file, the entries of a folder with their exact names,
and the real path of a path after symbolic links.

## Target

| Field | Type | Rule |
| --- | --- | --- |
| root | `project` \| `std` \| `dependency(<name>)` | |
| path | path | Relative to the root, with `/` |
| kind | `source` \| `asset` \| `json` \| `declaration` | |

A failed resolution is a diagnostic: a `module::` code of `contracts/resolution.md`, the message, an optional rewrite
and the span of the specifier.

