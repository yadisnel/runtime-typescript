# Implementation plan: 070 Development with AI agents

**Branch**: `070-ai-agent-development` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

A migration tool in the compiler family, skills shipped with the toolchain, and an evaluation harness in `xtask`.

## Technical context

- Language: Rust; skills in Markdown.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Every symbol has a static type |
| II. One core | Complies | State per core; nothing shared mutable |
| III. One compiler | Complies | Tests run in development and release builds |
| IV. Linux | Complies | Both targets |
| V. Batteries | Complies | Module of the standard library |
| VI. Secure | Complies | Inputs validated; errors with stable codes |
| VII. Verification first | Complies | Tests of each symbol before it |
| VIII. Performance | Complies | Budget below |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies |  |

## Structure

```text
crates/rt-migrate/src/{next.rs, express.rs, remix.rs, react.rs, report.rs}
crates/rt-project/templates/skills/
evals/{tasks/, results/}
crates/xtask/src/agent_eval.rs
```

## Performance budget

SC-001.

## Complexity tracking

None.
