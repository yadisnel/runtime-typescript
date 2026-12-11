# Data model: 006 Parser and module graph

## Module

| Field | Type | Rule |
| --- | --- | --- |
| id | u32 | Dense index in the graph |
| path | path | Canonical, relative to its root (project, toolchain, dependency) |
| root | `project` \| `std` \| `dependency(<name>@<version>)` \| `crate(<name>)` | |
| kind | `source` \| `asset` \| `json` \| `declaration` | |
| entry | none or `main` \| `page` \| `endpoint` \| `middleware` \| `layout` \| `config` \| `test` \| `server-functions` | |
| route | pattern or none | `contracts/routes.md` |
| server_only | bool | `*.server.ts` |
| imports | list of (specifier, span, target id, kind `value` \| `type`, JSON attribute) | Static imports and re-exports with a source, in file order; `import()` calls of island code join with 043 T005 (D-059) |
| hash | 32 bytes | FR-014 |

## Graph

Modules in topological post-order (initialization order), the list of strongly connected components for cycles, and
the list of entry points.
