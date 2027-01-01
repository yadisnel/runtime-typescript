# rt

rt compiles TypeScript to machine code. You write a web application or an API in a strict subset of TypeScript, and
`rt build` gives you one Linux executable with your program, its assets, the standard library and the HTTP server
inside. The machine that runs it needs neither Node nor `node_modules`.

```ts
// src/routes/books/[id].ts answers GET /books/1
import { type Ctx, HttpError } from "rt:http";
import { sql } from "rt:sql";

import "../../config.ts"; // opens the database

interface Book {
  id: i32;
  title: string;
}

export async function GET(ctx: Ctx<{ id: i32 }>): Promise<Response> {
  const { id } = ctx.params;
  const book = await sql<Book>`select id, title from books where id = ${id}`.maybeOne();
  if (book === undefined) {
    throw new HttpError(404, `There is no book ${id}`);
  }
  return ctx.json(book);
}
```

- The types are used when the program runs too: the body of a request and its query are checked against the type that
  you give them.
- The program runs one thread per core. What a request allocates is freed at once when it ends, without a garbage
  collector. Values that outlive it, such as a cache, go to the heap of their core, which has its own collector, so a
  collection in one core does not stop the others.
- HTTP/1.1, HTTP/2, TLS, WebSockets, SQL, sessions, jobs, mail, logs and metrics are in the standard library.
- Pages are written in JSX and rendered on the server. Only the components that you mark as islands send code to the
  browser.

> [!WARNING]
> rt is in development: the version is 0.1.0, there is no published release and the APIs change. Do not use it in
> production yet.

## Install

rt runs on Linux, on x86_64 and arm64. On macOS or Windows, use a container or a virtual machine.

There are no binaries to download yet, so you build it from the source. You need git, a C compiler and
[rustup](https://rustup.rs), which brings the right version of Rust.

```sh
git clone https://github.com/yadisnel/runtime-typescript
cd runtime-typescript
scripts/install-from-source.sh
export PATH="$HOME/.rt/source/bin:$PATH"
rt version
```

The [installation guide](docs/install.md) explains how to do it in a container and what `rt build --release` needs.

## Your first project

```sh
rt new shop --template api
cd shop
rt check   # find the errors without building
rt dev     # run it, and build it again when a file changes
rt test    # run the tests
rt build   # make the executable, dist/shop
```

The program listens on port 3000. Start it and ask it from another terminal:

```sh
./dist/shop
curl localhost:3000
```

The templates are `minimal` (one file), `api` (an HTTP API with SQLite) and `fullstack` (a page and its API). Follow
[the first steps](docs/getting-started.md) to add a table, a route and a test.

## What a program looks like

The path of a file in `src/routes/` is its address, and the functions that it exports are its methods. This one is from
[`examples/rest-api`](examples/rest-api):

```ts
interface Draft {
  readonly title: string & MinLength<1> & MaxLength<200>;
  readonly author: string & MinLength<1> & MaxLength<100>;
  readonly year: i32 & Min<1450> & Max<2100>;
}

export async function PUT(ctx: Ctx<{ id: i32 }>): Promise<Response> {
  const { id } = ctx.params;
  const draft = await ctx.body<Draft>();
  const isNew = await put(id, draft);
  return ctx.json({ id, ...draft }, { status: isNew ? 201 : 200 });
}
```

A body that is no `Draft` gets a 400 with a list of what is wrong. A year written as a text is this entry:

```json
{ "pointer": "/year", "code": "type", "detail": "Expected i32, received string." }
```

| Example | What it shows |
| --- | --- |
| [`hello`](examples/hello) | The smallest server |
| [`rest-api`](examples/rest-api) | Routes, parameters, validation, middleware, PostgreSQL with migrations and tests |
| [`fullstack`](examples/fullstack) | Accounts, forms, SQLite, a chat and pages in two languages |

## Standard library

| Area | Modules |
| --- | --- |
| Web | `rt:http`, `rt:ui`, `rt:ws`, `rt:sse`, `rt:auth`, `rt:validate`, `rt:i18n`, `rt:content` |
| Data | `rt:sql`, `rt:sqlite`, `rt:postgres`, `rt:mysql`, `rt:redis`, `rt:nats`, `rt:storage`, `rt:cache` |
| Operation | `rt:config`, `rt:log`, `rt:metrics`, `rt:trace`, `rt:mail`, `rt:cli` |
| Base | `rt:core`, `rt:fs`, `rt:net`, `rt:time`, `rt:timer`, `rt:sync`, `rt:json`, `rt:encoding`, `rt:bytes`, `rt:text`, `rt:num`, `rt:crypto`, `rt:collections`, `rt:result` |
| Build and tests | `rt:test`, `rt:comptime` |

`fetch`, `Request`, `Response`, `URL`, streams and `crypto.subtle` are global. The [documentation](docs/README.md) links
the reference of each module.

## Differences from JavaScript

rt takes the TypeScript whose types can be known when it compiles. `any`, `eval`, `==` between values that are not
`null`, and objects that gain properties are errors of compilation, and `rt explain <code>` explains each one with an
example. Packages of npm do not run on rt.

There are native numeric types (`i32`, `i64`, `u8`, `u32`, `u64`, `f32`, `f64`) besides `number`. A variable of a module
exists once per core.

The guide to [the language](docs/language.md) explains what changes, and [the list of
divergences](docs/js-divergences.md) has the differences that you can observe. `rt migrate` converts a project of
Next.js or Remix into a new one and tells you what it could not convert.

## Editors

`rt lsp` is a language server. The folder [`editors`](editors) has the extension for Visual Studio Code and the settings
for Helix, Neovim and Zed.

## Help and contributions

Open an [issue](https://github.com/yadisnel/runtime-typescript/issues) for a bug or a question. For a vulnerability,
follow the [security policy](SECURITY.md). [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build rt, run its tests and
send a change.

## License

[MIT](LICENSE). Some crates derive from other projects and keep their licenses, which are in
[`third-party`](third-party/README.md) and [NOTICE](NOTICE). `<your program> --rt-licenses` prints those that an
executable carries.
