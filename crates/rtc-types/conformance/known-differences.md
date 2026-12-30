# Known differences

Each test of the official suite or of the corpus of rt whose errors are at other positions here by a decision, with its cause (SC-002). The
command `cargo xtask tsc-agree` reads the first column.

| Test | Cause |
| --- | --- |
| `conformance/controlFlow/controlFlowIfStatement` | `JSON.parse` returns `unknown` and not `any` (019 FR-009, 003 FR-015), so its result is not assigned to another type before it is checked. |
| `conformance/jsdoc/tsNoCheckForTypescript` | No comment turns the checker off (063, `contracts/api-fmt-lint.md`), so the errors of a file with `@ts-nocheck` are reported. |
| `conformance/jsdoc/tsNoCheckForTypescriptComments1` | No comment turns the checker off (063, `contracts/api-fmt-lint.md`), so the errors of a file with `@ts-nocheck` are reported. |
| `conformance/jsdoc/tsNoCheckForTypescriptComments2` | No comment turns the checker off (063, `contracts/api-fmt-lint.md`), so the errors of a file with `@ts-nocheck` are reported. |
| `compiler/promiseTry` | No comment turns the checker off (063, `contracts/api-fmt-lint.md`), so the error on the line below a `@ts-expect-error` is reported. |
| `compiler/unusedImportWithSpread` | No comment turns the checker off (063, `contracts/api-fmt-lint.md`), so the error on the line below a `@ts-ignore` is reported. |
| `m1/optional-element-compound` | `held["count"] *= 2` reads a property that may be missing, which gives `NaN`. The official compiler rejects `held.count *= 2` and a read of `held["count"]`, but takes this form under `exactOptionalPropertyTypes`; rt rejects the three (TS2532). |
| `m1/growing-lets` | `let list;` assigned `{ list }` in a loop has a longer type at each turn. The official compiler gives it `{ list: undefined } \| undefined`, which is wrong from the second turn on; rt reports its declaration (TS7034, 007 FR-003). |
