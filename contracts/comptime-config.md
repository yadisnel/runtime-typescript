# Contract: `[comptime]` in `rt.toml`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `read` | list of globs relative to the project or package root | `[]` | Files `comptime` may read |
| `timeout` | duration | `"30s"` | Wall-clock limit per worker run |
| `memory` | size | `"2GiB"` | Address-space limit of the worker |

A pattern is a path with `/` between its names. `*` stands for any characters of a name, `?` for one, and a name that is
`**` for any number of folders, none included. A name that starts with `.` is matched only by a pattern that writes the
dot. A pattern that starts with `/` or has a `..` declares nothing.
