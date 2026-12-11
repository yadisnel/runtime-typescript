# Implementation plan: 064 Language server and editors

**Branch**: `064-lsp-and-editors` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

An LSP server crate on the compiler crates; editor files without dependencies.

## Technical context

- Languages: Rust and plain JavaScript for the VS Code extension.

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
crates/rt-lsp/src/{lib.rs, server.rs, overlay.rs, handlers/}
editors/{vscode/, neovim/, helix/, zed/}
crates/xtask/src/vsix.rs
crates/rt-mcp/src/{lib.rs, server.rs, tools.rs, resources.rs, prompts.rs}
```

## Performance budget

SC-002.

## Complexity tracking

None.
