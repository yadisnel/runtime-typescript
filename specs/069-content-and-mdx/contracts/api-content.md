# Contract: content collections and MDX

Exports of `rt:content` and route conventions.

### `defineCollection`

```ts
function defineCollection<T>(options: { dir: string; format: "md" | "mdx" | "json" | "yaml"; schema?: Validator<T> }): Collection<T>;
```

A folder of content files whose frontmatter is validated against `T` at build time through `comptime` (with the folder declared in `[comptime] read`); an invalid file fails the build with its path and the problems.

### `Collection.prototype.all`

```ts
all(): readonly Entry<T>[];
```

Every entry, compiled at build time into read-only data.

### `Collection.prototype.get`

```ts
get(slug: string): Entry<T> | undefined;
```

As described.

### `Entry`

```ts
interface Entry<T> { slug: string; data: T; body: Component<object>; headings: { depth: i32; text: string; id: string }[]; readingTime: Duration }
```

As described.

### `markdown routes`

```ts
src/routes/**/*.md, *.mdx
```

Markdown and MDX files are pages: frontmatter becomes metadata (068), the body is rendered at build time as static HTML; MDX may import and use components and islands.

### `markdown rendering`

```ts
CommonMark 0.31 with GitHub tables, task lists, footnotes, autolinks and heading ids
```

Code blocks are coloured at build time with TextMate grammars into classes, no client JavaScript.

### `MdxComponents`

```ts
export const components: MdxComponents;
```

Overrides the element used for each Markdown node (headings, links, code blocks) per folder.
