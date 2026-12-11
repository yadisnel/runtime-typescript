# CLAUDE.md — editors/

The root `CLAUDE.md` applies here in full. This folder holds the editor integrations of `rt lsp` (064, D-033): the VS
Code extension in `vscode/`, dependency-free JavaScript packed by `cargo xtask vsix`, and the configuration files for
Neovim, Helix and Zed.

- The extension has no npm dependency; it uses only the VS Code API and talks LSP over standard input and output.
- Every feature of the extension is a feature of `rt lsp`; the extension only starts the server and shows its results.
