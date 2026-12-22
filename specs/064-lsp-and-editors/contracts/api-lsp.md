# Contract: the language server and editor integrations

LSP methods implemented and editor files.

### `rt lsp`

```ts
rt lsp [--stdio]
```

A Language Server Protocol 3.17 server over standard input and output, using the compiler's incremental pipeline (018) and the checker (007).

### `textDocument/publishDiagnostics`

```ts
notification
```

Diagnostics of 016 and lint findings of 063, on open, change (debounced 100 ms) and save. After a change, the server checks the document with what it imports, and 400 ms later the whole project.

### `textDocument/completion`

```ts
request
```

Members, locals, imports (with auto-import of `rt:*` exports and project modules), JSX elements and props, route paths in `ctx.redirect`, i18n keys (049), `rt.toml` keys.

In a tag, the names that fit are the components in scope and those an import brings. After the name of a component they are the props that the tag does not have yet, also while it has no `/>`. In `rt.toml` they are the keys that the table of the cursor lacks, each with what it takes and its default, the tables that the file lacks, and the values of a key that takes one of a few. The manifest does not have to parse.

### `textDocument/hover`

```ts
request
```

Type, documentation (062), numeric type notes (`i64` native) and for allocations the region chosen by 008.

### `textDocument/definition`

```ts
request
```

As described.

### `textDocument/typeDefinition`

```ts
request
```

As described.

### `textDocument/references`

```ts
request
```

As described.

### `textDocument/implementation`

```ts
request
```

As described.

### `textDocument/rename`

```ts
request
```

Across the project, including route file moves when renaming a route parameter.

### `textDocument/codeAction`

```ts
request
```

Rewrites of strict-mode diagnostics, lint fixes, organize imports.

### `textDocument/formatting`

```ts
request
```

`rt fmt`.

### `textDocument/signatureHelp`

```ts
request
```

As described.

### `textDocument/documentSymbol`

```ts
request
```

As described.

### `workspace/symbol`

```ts
request
```

As described.

### `textDocument/semanticTokens/full`

```ts
request
```

Semantic token colouring, including native numeric types.

### `textDocument/inlayHint`

```ts
request
```

Inferred types, parameter names, and `i64`/`f64` choices of integer inference.

### `textDocument/foldingRange`

```ts
request
```

As described.

### `textDocument/selectionRange`

```ts
request
```

As described.

### `textDocument/codeLens`

```ts
request
```

Run and debug lenses for tests and routes (`GET /api/users/:id`).

### `editors/vscode`

```ts
editors/vscode/{package.json, extension.js, client.js, convert.js, syntaxes/sql.json}
```

The VS Code extension of D-033: starts `rt lsp`, registers `.ts` and `.tsx` in rt projects (detected by `rt.toml`), adds commands to run `rt dev`, `rt test` and `rt build`, and a task provider. The command
`rt.run` takes a command of rt and its arguments, and the lenses of the server name it. The grammar colours the SQL of the
`sql` templates. The path of `rt` is a setting of the machine (`rt.path`), and the extension does not run in a folder the
person does not trust. After the server ends by itself more than three times in three minutes, the extension says it and
does not start it again.

### `editors/neovim`

```ts
editors/neovim/rt.lua
```

Configuration for Neovim's built-in LSP client.

### `editors/helix`

```ts
editors/helix/languages.toml
```

As described.

### `editors/zed`

```ts
editors/zed/settings.json
```

As described.

### `rt mcp`

```ts
rt mcp [--http 127.0.0.1:7777]
```

Starts the MCP server; registered in a project's `.mcp.json` by `rt new`.

### `rt_check`

```ts
tool rt_check({ paths?: string[] }) → { diagnostics: Diagnostic[] }
```

Diagnostics of 016 in their JSON form, with rewrites.

### `rt_fix`

```ts
tool rt_fix({ codes?: string[]; paths?: string[] }) → { edits: TextEdit[]; applied: boolean }
```

Applies the machine-applicable rewrites; annotated as changing files.

### `rt_explain`

```ts
tool rt_explain({ code: string }) → { text: string; wrong: string; right: string }
```

The explanation page of a diagnostic code.

### `rt_docs`

```ts
tool rt_docs({ query: string; module?: string }) → { symbols: { name: string; signature: string; doc: string; example?: string }[] }
```

Search of the standard library contracts and of the project's own exports by name and text.

### `rt_equivalent`

```ts
tool rt_equivalent({ from: string }) → { rt: string; example: string; notes: string }
```

What to use in rt for an API of another framework (`useState`, `express.Router`, `prisma.user.findMany`, `z.object`), from the equivalence table of 016.

### `rt_type_at`

```ts
tool rt_type_at({ file: string; line: i32; column: i32 }) → { type: string; symbol?: string }
```



### `rt_routes`

```ts
tool rt_routes() → { routes: { pattern: string; methods: string[]; file: string; kind: string }[] }
```



### `rt_server_functions`

```ts
tool rt_server_functions() → { functions: { name: string; kind: string; file: string; input: string; output: string }[] }
```



### `rt_test`

```ts
tool rt_test({ filter?: string; paths?: string[] }) → { passed: i64; failed: { name: string; file: string; message: string; diff?: string }[] }
```

Runs tests; annotated as running code.

### `rt_build`

```ts
tool rt_build({ release?: boolean }) → { ok: boolean; diagnostics: Diagnostic[]; output?: string }
```



### `rt_run_route`

```ts
tool rt_run_route({ method: string; path: string; body?: string; headers?: Record<string, string> }) → { status: i32; headers: Record<string, string>; body: string }
```

Calls a route through the in-process test server of 055; annotated as running code.

### `rt_registry_search`

```ts
tool rt_registry_search({ query: string }) → { packages: { name: string; version: string; description: string }[] }
```


