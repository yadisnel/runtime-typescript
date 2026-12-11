# Implementation plan: 016 Diagnostics

**Branch**: `016-diagnostics` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-diag` holds the diagnostic type, the three renderers (terminal, JSON, SARIF), the catalogue and the generated code
enum. Each compiler crate creates diagnostics through the enum, so a code without a catalogue entry does not compile.

## Technical context

- Language: Rust; catalogue entries in TOML with Markdown explanation pages.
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
crates/rtc-diag/src/{lib.rs, diagnostic.rs, terminal.rs, json.rs, sarif.rs, fix.rs, explain.rs}
crates/rtc-diag/catalogue/<family>/<name>.toml + <name>.md
crates/rtc-diag/build.rs
```

## Performance budget

Rendering 1,000 diagnostics under 10 ms.

## Complexity tracking

None.
