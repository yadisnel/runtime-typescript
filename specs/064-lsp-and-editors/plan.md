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
crates/rt-project/src/{project.rs, manifest.rs, analysis.rs, linted.rs, ...}
crates/rt-lsp/src/{lib.rs, message.rs, server.rs, overlay.rs, uri.rs, handlers/}
editors/{vscode/, neovim/, helix/, zed/}
crates/xtask/src/vsix.rs
crates/rt-project/src/fix.rs
crates/rt-mcp/src/{lib.rs, shape.rs, project.rs, docs.rs, declared.rs, library.rs, tools.rs, resources.rs}
crates/rt-mcp/src/{prompts.rs, server.rs, http.rs}
```

`rt-project` is what `rt-cli` had to read a project and check it, in a crate of its own: `rt lsp` is a command of
`rt-cli`, so the server cannot depend on it.

## Performance budget

SC-002.

## Complexity tracking

None.
