# Implementation plan: 016 Diagnostics

**Branch**: `016-diagnostics` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-diag` holds the diagnostic type, the three renderers (terminal, JSON, SARIF), the catalogue and the generated code
enum. A test reads the sources of the compiler crates and fails when one names a code without a page.
`rtc-hints` adds the rewrites to the diagnostics and finds the habits: it reads the syntax tree, which `rtc-diag` cannot
do because `rtc-syntax` depends on it.

## Technical context

- Language: Rust; the catalogue is one Markdown page per code, with its fields before the text.
- Testing: snapshot tests of each renderer; a test that every code has a producing program.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Every rejection has a rewrite |
| II. One core | n/a | |
| III. One compiler | n/a | |
| IV. Linux | n/a | |
| V. Batteries | n/a | |
| VI. Secure | n/a | |
| VII. Verification first | Complies | Expected outputs first |
| VIII. Performance | n/a | |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rtc-diag/src/{lib.rs, diagnostic.rs, report.rs, terminal.rs, json.rs, sarif.rs, fix.rs, explain.rs, equivalents.rs}
crates/rtc-hints/src/{lib.rs, habits.rs, rewrites.rs, vars.rs}
crates/rt-cli/src/cmd/{explain.rs, fix.rs}
crates/rtc-diag/src/{catalogue.rs, page.rs, examples.rs, source_map.rs, width.rs}
crates/rtc-diag/catalogue/<family>/<name>.md
crates/rtc-diag/build.rs
crates/rt-cli/tests/{catalogue.rs, equivalents.rs, fix.rs, habits.rs}
crates/rtc-tests/catalogue/<family>/<name>.expected
crates/rtc-tests/habits/<name>/{habit.ts, habit.expected, rt.ts}
crates/rtc-tests/std/<module>/mod.ts
crates/rtc-tests/tests/rewrites.rs
```

## Performance budget

Rendering 1,000 diagnostics under 10 ms.

## Complexity tracking

None.
