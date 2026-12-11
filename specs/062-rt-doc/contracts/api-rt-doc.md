# Contract: `rt doc`

The command, the comment syntax and the OpenAPI generator.

### `rt doc`

```ts
rt doc [--open] [--out <dir>] [--json] [--private]
```

Generates HTML documentation of the project's public API from its types and doc comments: one page per module with every export, its signature as declared, its comment rendered from Markdown, examples, and links between types; `--json` writes the machine-readable form; `--private` includes non-exported items.

### `doc comments`

```ts
/** Summary line.
 *
 * Longer description in Markdown.
 * @param name description
 * @returns description
 * @throws {ValidationError} when …
 * @example
 * ```ts
 * const x = f(1);
 * ```
 */
```

TSDoc syntax; `@example` blocks are compiled and run as tests by `rt test --doc`.

### `rt test --doc`

```ts
rt test --doc
```

Compiles and runs every `@example` block of the project as a test.

### `openapi`

```ts
rt doc --openapi [--out openapi.json]
```

Generates an OpenAPI 3.1 document of the HTTP routes and server functions from their types (parameters, query, bodies, responses) with JSON Schemas from 048.

### `rt doc --llms`

```ts
rt doc --llms [--out <dir>]
```

Writes `llms.txt` and `llms-full.txt`.
