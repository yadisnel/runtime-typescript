# Known differences

Each test of the official suite whose errors are at other positions here by a decision, with its cause (SC-002). The
command `cargo xtask tsc-agree` reads the first column.

| Test | Cause |
| --- | --- |
| `conformance/controlFlow/controlFlowIfStatement` | `JSON.parse` returns `unknown` and not `any` (019 FR-009, 003 FR-015), so its result is not assigned to another type before it is checked. |
