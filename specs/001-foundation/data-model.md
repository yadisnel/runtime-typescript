# Data model: 001 Foundation

## Origin row (`docs/origin.md`, inventory tables)

| Field | Type | Rule |
| --- | --- | --- |
| file | path | Destination path in the workspace |
| source | repository and commit | Where the file came from |
| license | SPDX expression | Each term in the D-046 list |
| sha256 | hex, 64 characters | SHA-256 of the file content at copy or import |
| used by | list of crate names | Workspace crates that depend on it |

## Gate result (`target/xtask/ci.json`)

| Field | Type | Rule |
| --- | --- | --- |
| gate | string | One of `fmt`, `lint`, `check-deps`, `test`, `coverage`, `miri`, `strict-suite`, `differential`, `bench-reference`, `specs` |
| status | `ok` or `failed` | |
| duration_ms | integer | Wall time |
| findings | list of strings | One per problem, empty on `ok` |

## Coverage summary (`target/coverage/summary.json`)

| Field | Type | Rule |
| --- | --- | --- |
| unit | string | Crate name or `std/<module>` |
| lines, functions, branches | percentage with one decimal | Measured by `llvm-cov` |
