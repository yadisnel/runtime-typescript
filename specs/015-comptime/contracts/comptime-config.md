# Contract: `[comptime]` in `rt.toml`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `read` | list of globs relative to the project or package root | `[]` | Files `comptime` may read |
| `timeout` | duration | `"30s"` | Wall-clock limit per worker run |
| `memory` | size | `"2GiB"` | Address-space limit of the worker |
