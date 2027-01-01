# Contract: the language server and editor integrations

LSP methods implemented and editor files.

### `rt lsp`

```ts
rt lsp [--stdio]
```

A Language Server Protocol 3.17 server over standard input and output, using the compiler's incremental pipeline and the checker.

### `textDocument/publishDiagnostics`

```ts
notification
```

Diagnostics and lint findings, on open, change (debounced 100 ms) and save. After a change, the server checks the document with what it imports, and 400 ms later the whole project.

A document that the editor has open and the disk does not have yet is a file of its project: it is checked, and the routes
of the project have its own.

### `workspace/didChangeWatchedFiles`

```ts
notification
```

What another program writes, such as a change of branch or `rt check --fix`. The server registers the files it reads with
`client/registerCapability`, when the editor says that it can watch them: the code, `rt.toml`, `rt.lock` and what the code
imports. It checks the open projects again 100 ms after a change, or before the next request. It takes no notice of a
document that the editor has open, whose text is that of the editor, nor of the folders that rt and other tools write
inside the one that the editor has open: `target`, `dist`, `node_modules` and those whose name starts with a point.

### `textDocument/completion`

```ts
request
```

Members, locals, imports (with auto-import of `rt:*` exports and project modules), JSX elements and props, route paths in `ctx.redirect`, i18n keys, `rt.toml` keys.

A text that is the first argument of a call takes the keys of the messages in `t`, and the texts of the type of the
parameter in any other function.

In a tag, the names that fit are the components in scope and those an import brings. After the name of a component they are the props that the tag does not have yet, also while it has no `/>`. In `rt.toml` they are the keys that the table of the cursor lacks, each with what it takes and its default, the tables that the file lacks, and the values of a key that takes one of a few. The manifest does not have to parse.

### `textDocument/hover`

```ts
request
```

Type, documentation, numeric type notes (`i64` native) and for allocations the region chosen.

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

A route parameter is a name of the first type argument of `Ctx` that the path of the file has too: `id` in
`Ctx<{ id: string }>` of `src/routes/users/[id].ts`. Its rename gives `documentChanges`: the texts first, with the imports
that name the file, `import("…")` included, and then the move of the file or of the folder. When the name is of a folder, the parameter changes in
every route inside it. A path that another route has already is refused.

### `textDocument/codeAction`

```ts
request
```

Rewrites of strict-mode diagnostics, lint fixes, organize imports.

Organize imports sorts each group of imports between empty lines and takes away the names that nobody uses. The comments
before an import and the one that begins on its last line go with it.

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

The VS Code extension: starts `rt lsp`, registers `.ts` and `.tsx` in rt projects (detected by `rt.toml`), adds commands to run `rt dev`, `rt test` and `rt build`, and a task provider. The command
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

It speaks the revision 2026-07-28 of the protocol, where each request carries its version, and 2025-11-25 and 2025-06-18,
which start with `initialize`. Without `--http`, a message is a line of standard input or output. With `--http`, the
server is at `/mcp` of that address, which has to be one of loopback, and each request has its answer in one JSON body. It
refuses with 403 a request whose `Origin` or `Host` is not of loopback, so a page of the web cannot call it.

`tools/list` has the tools that this version of rt can run. A tool that fails, as with a path out of the project, answers
with `isError` and the reason. Every other answer has its JSON in `structuredContent`, with the `outputSchema` of the
tool, and the same JSON as text. Paths are those of the project, with `/`. Each call reads the files as they are on the
disk.

### `rt_check`

```ts
tool rt_check({ paths?: string[] }) → { diagnostics: Diagnostic[] }
```

Diagnostics in their JSON form, with rewrites.

### `rt_fix`

```ts
tool rt_fix({ codes?: string[]; paths?: string[] }) → { edits: TextEdit[]; applied: boolean }
```

Applies the machine-applicable rewrites; annotated as changing files.

`edits` has one change for each file, from the first byte that differs to the last, over the text the file had. `applied`
says whether a file changed. With `codes`, only the rewrites of those diagnostics are made.

### `rt_explain`

```ts
tool rt_explain({ code: string }) → { text: string; wrong: string; right: string }
```

The explanation page of a diagnostic code. `wrong` and `right` are its examples; a line `// src/a.ts` starts each file of
an example that has several.

### `rt_docs`

```ts
tool rt_docs({ query: string; module?: string }) → { symbols: { module: string; name: string; signature: string; doc: string; example?: string }[] }
```

Search of the standard library contracts and of the project's own exports by name and text.

`module` is what an import writes (`rt:http`), the path of a file of the project (`src/lib/total.ts`), or `global` for
what needs no import, such as `Array.prototype.at` and `i32`. The symbols whose name is the query come first, then those
whose name has it, and then those whose documentation has it, 50 at most. An empty query lists a module. `example` is the
`@example` of the documentation.

### `rt_equivalent`

```ts
tool rt_equivalent({ from: string }) → {
  equivalents: { from: string[]; framework: string; rt: string; example: string; notes: string }[];
}
```

What to use in rt for an API of another framework (`useState`, `express.Router`, `prisma.user.findMany`, `z.object`), from the equivalence table.
A short name gives a row for each framework that has it: `findMany` is of Prisma and of Drizzle. An API that is not in
the table is an error with the nearest names.

### `rt_type_at`

```ts
tool rt_type_at({ file: string; line: i32; column: i32 }) → { type: string; symbol?: string }
```

The type of the value at a position of a file, after narrowing there, and the name under it. Lines and columns count from
1, columns in UTF-16 units, as those of the diagnostics do.


### `rt_routes`

```ts
tool rt_routes() → { routes: { pattern: string; methods: string[]; file: string; kind: string; host?: string }[] }
```

The routes of `src/routes/`, in the order they are tried. `kind` is `page`, `endpoint` or `file`, one that a function
makes, such as `robots.txt` or the image of a page for social networks. The methods of an endpoint are
those its file exports, and the others have `GET`. `host` is that of the folder `(host=…)` of the file.


### `rt_server_functions`

```ts
tool rt_server_functions() → { functions: { name: string; kind: string; file: string; input: string; output: string }[] }
```

The server functions of the program. `kind` is `query`, `action`, `stream` or `form`, and `input` and `output` are types.


### `rt_test`

```ts
tool rt_test({ filter?: string; paths?: string[] }) → { passed: i64; failed: { name: string; file: string; message: string; diff?: string }[] }
```

Compiles the tests of the project and runs them; annotated as running code. `message` is the first line of what the test
says and `diff` the rest. Tests that do not compile are an error of the tool with the diagnostics as its text.

### `rt_build`

```ts
tool rt_build({ release?: boolean }) → { ok: boolean; diagnostics: Diagnostic[]; output?: string }
```

Builds the executable for the architecture of this machine; annotated as changing files. `output` is what `rt build` says
besides the diagnostics: the path and the size of the executable, or why there is none.


### `rt_run_route`

```ts
tool rt_run_route({ method: string; path: string; body?: string; headers?: Record<string, string> }) → { status: i32; headers: Record<string, string>; body: string }
```

Calls a route through the in-process test server; annotated as running code.

### `rt_registry_search`

```ts
tool rt_registry_search({ query: string }) → { packages: { name: string; version: string; description: string }[] }
```

Asks the registry of the project (`GET /api/v1/search`) for the packages that fit some words best; annotated as reading
from another machine. With `rt mcp --offline` it fails and says why.

### `rt://`

```ts
resource rt://routes | rt://server-functions | rt://config | rt://diagnostics | rt://docs/<module>
```

`rt://routes`, `rt://server-functions` and `rt://diagnostics` are the JSON of `rt_routes`, `rt_server_functions` and
`rt_check`. `rt://config` is the text of `rt.toml`. `rt://docs/<module>` is the JSON of `rt_docs` for every symbol of a
module, whose name is percent-encoded where a URI needs it.

### `prompts/get`

```ts
prompt add-route({ path: string }) | add-server-function({ name: string }) | add-migration({ name: string }) | add-module({ name: string })
```

The steps of a common task and the files it writes. The path of a route is that of the URL, with its parameters as
`/users/:id`, and the prompt gives the file that serves it.
