# Contract: content collections and MDX

Exports of `rt:content` and route conventions.

### `defineCollection`

```ts
function defineCollection<T>(options: { dir: string; format: "md" | "mdx" | "json" | "yaml"; schema?: Validator<T> }): Collection<T>;
```

A folder of content files whose frontmatter is validated against `T` at build time through `comptime`; an invalid file
fails the build with its path and the problems, as `content::frontmatter`. The compiler reads the folder itself, so
`[comptime] read` does not need it.

`dir` is a folder from that of the project, and the files of the folders inside it are of the collection too. The type of
the data and the options are written in the call: a call that the compiler cannot read is `content::collection`. The head of
a file is YAML between two lines `---`. A `json` or `yaml` file (`.yaml` or `.yml`) is all data. `schema` takes the
place of the validator of `T`.

### `Collection.prototype.all`

```ts
all(): readonly Entry<T>[];
```

Every entry, in the order of the slugs, compiled at build time into read-only data.

### `Collection.prototype.get`

```ts
get(slug: string): Entry<T> | undefined;
```

The entry of a file, whose slug is its path in the folder without the extension: `2026/first-post`.

### `Entry`

```ts
interface Entry<T> { slug: string; data: T; body: Component<object>; headings: { depth: i32; text: string; id: string }[]; readingTime: Duration }
```

`body` renders the text; that of a `json` or `yaml` file renders nothing. `readingTime` counts 200 words per minute, and
each character as a word in the scripts that write no spaces between them.

### `markdown routes`

```ts
src/routes/**/*.md, *.mdx
```

Markdown and MDX files are pages: frontmatter becomes metadata (068), the body is rendered at build time as static HTML; MDX may import and use components and islands.

- `src/routes/docs/start.md` is `/docs/start`, and an `index.mdx` is the page of its folder. The layouts and the error
  pages of its folders go around it, as around any other page. An `mdx-components.tsx` is no page.
- The head is a `Metadata`, checked when the program is built. What is wrong with it is `content::frontmatter`, or an
  error of `comptime` with the file and the field. A field that `Metadata` does not have is left out. A text of MDX without
  a head may export `metadata`.
- The sitemap of `sitemap.ts` has these pages too, but for those whose addresses have parameters, those that its function
  gives and those whose head says `robots: { index: false }`.

### `markdown rendering`

```ts
CommonMark 0.31 with GitHub tables, task lists, footnotes, autolinks and heading ids
```

Code blocks are coloured at build time with TextMate grammars into classes, no client JavaScript.

### `MdxComponents`

```ts
export const components: MdxComponents;
```

Overrides the element used for each Markdown node (headings, links, code blocks) per folder. The `mdx-components.tsx`
nearest to a text, from its folder to that of the project, exports `components` with the overrides. The tags that a text
of MDX writes itself are those elements.

A mistake in the tags, the expressions or the imports of a text of MDX is `content::mdx`, at its line.
