# Specification 064: Language server and editors

**Branch**: `064-lsp-and-editors` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M5 · **Source**: agent-development review of 11-12-2026 (D-055); design document section 4.3 (`rt check` fast enough to run on save through LSP) and chapter 16 (M5: LSP for editors); decisions D-033.

## Summary

`rt lsp` gives editors what they need to work with rt code: diagnostics on every change, completion with automatic
imports, hover with types and documentation, navigation, rename across the project, code actions that apply the
rewrites of strict-mode diagnostics, formatting, inlay hints and semantic token colouring. It reuses the incremental
compiler, so answers stay within the time of a keystroke. Editors without plugins still work through the official
compiler (003); the extension for VS Code and configurations for Neovim, Helix and Zed add rt's own checks.

## User stories

### Story 1: strict-mode errors while typing (P1)

As a developer in VS Code, I want `strict::dynamic-key` underlined as I type, with a quick fix.

Independent test: a scripted LSP session: open, edit, receive diagnostics, apply the code action.

Acceptance scenarios:

1. Given the program of section 4.3 open in the editor, when typed, then the diagnostic appears within 150 ms and the quick fix inserts the `HashMap` rewrite.

### Story 2: navigation and refactoring (P2)

As a developer, I want go to definition, references and rename to work across modules and route files.

Independent test: scripted sessions on `examples/fullstack`.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-lsp.md` exists with its behaviour.
- **FR-002**: The server keeps an in-memory overlay of open documents and uses the incremental pipeline of 018; diagnostics publish within 150 ms of a change on `examples/modules-200`. A document that changes is checked first with the interfaces of the modules it imports (006 FR-014), and the whole project when the editor rests: what depends on the rest of it, such as an export that nobody imports, waits for the second check. A request that only looks at a document and its imports does not wait for the project either.
- **FR-003**: Completion, hover and navigation answer within 50 ms at p95 on `examples/modules-200`.
- **FR-004**: Code actions expose every machine-applicable rewrite of 016 and fix of 063.
- **FR-005**: The VS Code extension has no npm dependencies (D-033), is packed by `cargo xtask vsix`, and activates only in folders with `rt.toml`.
- **FR-006**: Positions use UTF-16 units as LSP requires (006 FR-004).
- **FR-007**: `rt mcp` is a Model Context Protocol server (protocol revision of 2025-06-18 or later, standard input and output, and streamable HTTP on loopback) over the same incremental engine as `rt lsp`, with the tools of the contract; every tool answers structured JSON, reads only the project and the toolchain, and the tools that change files or run code (`rt_fix`, `rt_test`, `rt_run_route`) declare it in their annotations so the client can ask for confirmation.
- **FR-008**: The MCP server exposes the project as resources (`rt://routes`, `rt://server-functions`, `rt://config`, `rt://diagnostics`, `rt://docs/<module>`) and prompts for common tasks (add a route, add a server function, add a migration, add a module) that return the steps and files the conventions require.

### Success criteria

- **SC-001**: Every method of the contract has scripted session tests.
- **SC-002**: Latency budgets of FR-002 and FR-003 met on `examples/modules-200`.
- **SC-003**: The extension installs and works in VS Code stable in the e2e session.
- **SC-004**: A scripted MCP session (initialize, list tools, check a broken file, apply the fix, run the tests) passes against `examples/fullstack`; each tool answers within 200 ms except `rt_test` and `rt_build`.

## Edge cases

- A file outside any rt project: the server answers nothing and logs it.
- A crashed request handler inside the server: the server logs it and keeps running.
