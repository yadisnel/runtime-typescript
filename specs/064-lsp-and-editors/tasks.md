# Tasks: 064 Language server and editors

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [x] T001 [US1] `crates/rt-lsp/tests/`: scripted LSP sessions for diagnostics and code actions; fail first (FR-002, FR-004)
- [x] T002 [US2] `crates/rt-lsp/tests/`: scripted navigation and rename sessions; fail first (FR-003)

## Phase 2: the server and editors
- [ ] T003 [US1] `crates/rt-lsp` and `editors/`: `rt lsp`, `textDocument/publishDiagnostics`, `textDocument/completion`, `textDocument/hover`, `textDocument/definition`, `textDocument/typeDefinition`, `textDocument/references`, `textDocument/implementation`, `textDocument/rename`, `textDocument/codeAction`, `textDocument/formatting`, `textDocument/signatureHelp`, `textDocument/documentSymbol`, `workspace/symbol` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006)
- [ ] T004 [US1] `crates/rt-lsp` and `editors/`: `textDocument/semanticTokens/full`, `textDocument/inlayHint`, `textDocument/foldingRange`, `textDocument/selectionRange`, `textDocument/codeLens`, `editors/vscode`, `editors/neovim`, `editors/helix`, `editors/zed` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006)
- [x] T005 `crates/rt-lsp/src/overlay.rs`: overlay documents and incremental checks (FR-002)
- [x] T006 `crates/rt-lsp/src/overlay.rs` and `LineIndex::offset` of `crates/rtc-diag/src/source_map.rs`: UTF-16 positions (FR-006)
- [x] T007 `crates/xtask/src/vsix.rs`: `cargo xtask vsix` packer, and in `check-deps` that the extension needs nothing of npm (FR-005)

## Development with AI agents (D-055)

- [ ] T008 scripted MCP session tests against `examples/fullstack`; fail first (FR-007, SC-004)
- [ ] T009 `crates/rt-mcp/src/server.rs`: `rt mcp` over standard input and output and streamable HTTP with the tools `rt_check`, `rt_fix`, `rt_explain`, `rt_docs`, `rt_equivalent`, `rt_type_at` (FR-007)
- [ ] T010 the tools `rt_routes`, `rt_server_functions`, `rt_test`, `rt_build`, `rt_run_route`, `rt_registry_search` with their annotations (FR-007)
- [ ] T011 `crates/rt-mcp/src/resources.rs`: MCP resources `rt://` and prompts of `prompts/get` for routes, server functions, migrations and modules (FR-008)

T009, T010 and T011 stay open until the specifications they depend on have what each part reads. `tools/list`,
`resources/list` and `prompts/list` have only what works:

- `rt_equivalent` (T009) reads the table of equivalences of 016 T014.
- `rt_server_functions` (T010), `rt://server-functions` and the prompt `add-server-function` (T011) need the server
  functions of 044.
- `rt_test` and `rt_run_route` (T010) need the test runner and the test server of 055.
- `rt_registry_search` (T010) needs the registry of 061.
- `release` of `rt_build` (T010) needs the release builds of 052.
- The prompt `add-migration` (T011) needs the migrations of 036.

## Phase 3: closing
- [ ] T012 `docs/tracking.md`: latency measurements (SC-002)
- [ ] T013 VS Code e2e session and coverage of `rt-lsp` at 95 % (SC-001, SC-003)

