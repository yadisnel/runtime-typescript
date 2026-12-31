# Contract: `rt migrate`

What the conversion of each framework reads, what it writes and what it leaves.

## Every framework

`rt migrate <folder> --from <framework>` reads the `.ts`, `.tsx` and `.prisma` files of a folder, without `node_modules/`, `target/`,
`dist/`, `build/`, `coverage/`, hidden files, declarations and `*.config.ts`. The new project goes to `<folder>-rt`, or to
the folder of `--out`, which must be empty or not exist. It has the files of the template `minimal` without its example,
the converted files in the style of `rt fmt`, a copy of `public/` and the report, `migrate-report.md` unless `--report`
names another file. The folder that it reads does not change.

A function is converted whole or it stays as it was. What stays keeps its import of the framework, where `rt check` gives
a diagnostic `habit::`. The report has a section for each file of the old project, with the parts that are converted and
their new places, and the parts that are left and the reason of each one.

At its end it has the npm packages that the new project still imports, with the files that do and what to use in rt: the
modules of [npm-alternatives.md](./npm-alternatives.md), or a package of the registry, a crate or a C library when no module does what the
package did. The packages of the framework are not there, because each part that is left has its reason.

## Zod

The schemas are converted before the framework, in the projects of all of them.

A constant with a schema of `z`, of Zod 3 or 4, becomes a type of its file, in the place of the constant and of its
`z.infer`. The type has the name of that `z.infer`, or the one of the constant without `Schema`. Where the program uses
the schema it validates with `rt:validate`. A schema is converted with all that uses it, in all the files, or it stays in
all of them, where `rt check` gives `habit::zod-schema`.

| Zod | rt |
|-----|----|
| `z.object({ … })`, `z.infer<typeof User>` | `interface User { … }` |
| `z.string()`, `z.number()`, `z.boolean()`, `z.null()`, `z.unknown()`, `z.any()` | `string`, `number`, `boolean`, `null`, `unknown` |
| `z.literal("a")`, `z.enum(["a", "b"])` | `"a"`, `"a" \| "b"` |
| `z.array(…)`, `….array()`, `z.tuple([…])` | `T[]`, `[A, B]` |
| `z.discriminatedUnion("kind", […])`, `z.union([…])`, `….or(…)` | a union |
| `.optional()`, `.nullable()`, `.nullish()` | `name?: T`, `T \| null`, both |
| `.default(value)` of a field | a field that may be missing in the type of the input, and a function that gives it its value |
| `.min(n)`, `.max(n)`, `.length(n)`, `.nonempty()` of a text or a list | `MinLength<n>`, `MaxLength<n>` |
| `.min(n)`, `.gte(n)`, `.max(n)`, `.lte(n)`, `.nonnegative()`, `.nonpositive()` of a number | `Min<n>`, `Max<n>` |
| `.int()`, `z.int()`, and with them `.positive()`, `.negative()`, `.gt(n)`, `.lt(n)` | `Integer`, `Min<n + 1>`, `Max<n - 1>` |
| `.trim()` before the other checks | `Trim` |
| `.regex(/…/)` | `Pattern<"…">` |
| `z.email()`, `z.uuid()`, `z.iso.datetime({ offset: true })`, and the same after `z.string()` | `Email`, `Uuid`, `Iso8601` |
| `A.extend({ … })`, `A.merge(B)`, `A.partial()`, `A.pick({ … })`, `A.omit({ … })` | a type with the fields that are left |
| `User.parse(value)` | `validate<User>(value)`, or `ctx.body<User>()` for the body of the request |
| `const read = User.safeParse(value)`, `read.success`, `read.data`, `read.error.issues` | `tryValidate<User>(value)`, `read.ok`, `read.value`, `read.error.issues` |

These things are not the same, and the report says so in each schema that has them:

- a message of its own is not in the type, and the messages, the codes and the paths of the issues are those of rt;
- `MinLength` and `MaxLength` count graphemes, Zod 3 counts UTF-16 units and Zod 4.5 code points;
- `Integer` takes an integer over 2^53, which `int` of Zod 4 refuses;
- `Email` is the format of `<input type="email">`, which takes some addresses that Zod refuses, such as `ana@example`.

These parts are left:

- `refine`, `superRefine`, `check`, `transform`, `pipe`, `preprocess`, `catch`, `brand` and `coerce`, which run code of the
  program or change the value: `custom` of `rt:validate` declares a check;
- `z.date`, `z.bigint`, `z.map`, `z.set`, `z.record`, `z.lazy`, `z.instanceof`, `z.strictObject`, `z.looseObject`, `strict`,
  `passthrough` and `catchall`, whose types `rt:validate` does not have or reads in another way;
- `url`, which takes every scheme in Zod and `http` and `https` in rt, the other formats of a text, a text that is
  changed, and a limit that is not a number written there;
- `positive`, `gt` and the like of a number that may have decimals, and `multipleOf`;
- a regular expression with flags, or with an escape that the flag `u` refuses;
- a union of objects without a field that tells them apart, because Zod takes the first one that fits;
- a default that is not a value written there, or in an object that another schema has inside;
- a schema that the program gives to a function, reads the `shape` of or makes inside a function;
- the result of `safeParse` when the program does something else with it, such as `error.flatten()` or the `path` of an
  issue, which is a text in rt.

## The database

The schema of Drizzle or of Prisma becomes the first migration of the new project, `migrations/0001_schema.sql`, with the
names that the library gives to its constraints and indexes, and `rt sql prepare` checks the queries with it. Each table
that a query reads has a type with the name of its model. A query becomes a template `sql` with its columns by their names, whose
values are parameters.

A function is converted with all its queries or it stays as it was. The client of the library becomes a database of rt
with the same name, which is also the one that `sql` uses. When a function stays, the client and its schema stay for it,
and the other functions use a second constant, `database`, beside the client. With SQLite and an address that the program
has written, `rt.toml` has it in `[database]`.

A database that has those tables already must not run that migration: its `[database]` has `migrate = false`.

These parts are left in both libraries, because no single SQL query does the same or the text of the query is not known:

- a relation that is read or written with its row: `with` and `include`, a nested `create` or `connect`;
- a condition, an order or a list of columns that is not written in the call, such as one in a variable;
- a value that may be `undefined`, which both libraries leave out of the query;
- a query that is not awaited where it is written, such as those of a `Promise.all`;
- a column of a type that rt does not read as the library does: a date in MySQL, a date in SQLite, JSON, and a type of the
  program;
- a function that takes the client as an argument.

A schema is converted whole. When a table has something that is not in the lists below, the schema and all the queries stay.

### Drizzle

| Drizzle | rt |
|---------|----|
| `pgTable`, `mysqlTable` and `sqliteTable` with their columns, `pgEnum` | `create table`, `create type` |
| `.primaryKey()`, `.notNull()`, `.unique()`, `.default(value)`, `.defaultNow()`, `.references(() => t.id, { onDelete })` | the same in SQL |
| `index`, `uniqueIndex`, `unique` and `primaryKey` of the table | `create index`, a constraint |
| `drizzle(…)` with its driver | `postgres.connect(…)`, `mysql.connect(…)` or `sqlite.open(…)`, and `useDatabase(db)` |
| `typeof books.$inferSelect`, `InferSelectModel<typeof books>` | the type of the table |
| `db.select().from(books)`, and with the columns `{ id: books.id }` | ``db.sql<Book>`select … from books` `` |
| `.where(…)` with `eq`, `ne`, `gt`, `gte`, `lt`, `lte`, `like`, `ilike`, `isNull`, `isNotNull`, `inArray`, `between`, `and`, `or`, `not` | `where …` |
| `.innerJoin(t, …)` with the columns written | `join t on …` |
| `.orderBy(asc(…), desc(…))`, `.limit(n)`, `.offset(n)` | `order by`, `limit`, `offset` |
| `db.insert(books).values({ … })`, `.returning()` | `insert into …`, `returning …` |
| `db.update(books).set({ … }).where(…)`, `db.delete(books).where(…)` | `update …`, `delete from …` |
| `db.query.books.findFirst({ where, orderBy })`, `findMany` | `.maybeOne()` with `limit 1`, the list |
| `db.transaction(async (tx) => …)` | the same, with the queries of `tx` |

`$default`, `$onUpdate`, `onConflictDoUpdate`, `leftJoin`, `groupBy`, a subquery, `$count`, `prepare`, `notInArray`, a
template `sql` of Drizzle inside a query, and what a driver gives after a change without `returning` are left.

### Prisma

The schema is `schema.prisma`, or the files `.prisma` of `prisma/` and of `prisma/schema/`, and the client the one of
`new PrismaClient()`, also when a global variable keeps it. The file of the client has the types of the models and of the
enums that the program names.

| Prisma | rt |
|--------|----|
| `model`, `enum`, `@id`, `@@id`, `@unique`, `@@unique`, `@@index`, `@map`, `@@map`, `@relation`, `@default` | the tables, their constraints and their indexes |
| `prisma.book.findMany({ where, orderBy, take, skip, select })` | ``prisma.sql<Book>`select … from "Book"` `` |
| `findUnique`, `findFirst` | ``(await prisma.sql<Book>`…`.maybeOne()) ?? null`` |
| `equals`, `not`, `gt`, `gte`, `lt`, `lte`, `in`, `contains`, `startsWith`, `endsWith`, `AND`, `OR`, `NOT`, the name of a key of several columns | `where …` |
| `create({ data })`, `update({ where, data })`, `delete({ where })` | `insert`, `update` and `delete` with `returning` and `.one()` |
| `{ increment: n }`, `{ decrement: n }` in `data` | `"pages" = "pages" + n` |
| `createMany`, `updateMany`, `deleteMany` | the same with `.exec()`, whose `rowsAffected` is `count` |
| `count({ where })` | `select count(*) …` |
| `@updatedAt`, `@default(uuid())`, `@default(now())` | a value that the program gives, as the client does |
| `prisma.$transaction(async (tx) => …)`, `prisma.$disconnect()` | `prisma.transaction(async (tx) => …)`, `prisma.close()` |
| `Book`, `State` and `State.NEW` of the client | an interface, a union of texts, `"NEW"` |

These things are not the same:

- an `update` or a `delete` of a row that is not there fails with `ERR_SQL_NO_ROWS`;
- a variable with a negative number in `take`, which counts from the end in Prisma, is an error in PostgreSQL and in MySQL,
  and no limit in SQLite;
- the file of SQLite is in the folder of the project, and Prisma has it in the one of the schema.

These parts are left, besides those of both libraries:

- a value that may be `null` in a condition, for which Prisma asks `is null`;
- `findUniqueOrThrow`, `findFirstOrThrow`, `upsert`, `aggregate`, `groupBy`, `cursor`, `distinct`, `notIn`, `omit`,
  `mode: "insensitive"` and an order with `nulls`;
- a `create` that needs a value that only the client makes, such as `cuid()`;
- a change of one row in MySQL, which does not give the row back;
- a transaction with options or with a list of queries, `$queryRaw`, `$executeRaw`, `$connect` and a client with
  `$extends`;
- the types of `Prisma`, such as `Prisma.BookWhereInput`, and the code of an error, such as `P2002`.

## Express

The program is read from each `express()` through the routers that it mounts with `use`, also those of other files.

A file goes to `src/`, with its imports changed. One of `routes/` goes to `src/handlers/`, because each file of
`src/routes/` is a route in rt, and the one that calls `express()` is `src/app.ts`. A file that ends without code is not
written. `src/main.ts` imports `src/app.ts` when that file still does something as it starts.

| Express | rt |
|---------|----|
| `router.get("/users/:id", handler)`, also through `route` | `src/routes/users/[id].ts`, whose `GET` calls the function of the handler in its file |
| `/files/*` or `/files/*path` | `src/routes/files/[...path].ts` |
| a step between the path and the handler | the function of the route calls it with the handler as `next` |
| `use(step)`, `use("/users", step)` | the `middleware.ts` of the folder |
| `use((err, req, res, next) => …)` in the application | the first step of `src/middleware.ts`, with a `try` around `next()` |
| `express.json()`, `express.urlencoded()`, `cookie-parser` | nothing: `ctx.body` and `ctx.cookies` read them |
| `helmet()` | nothing: every answer has those headers |
| `cors(…)` | `cors(…)` |
| `listen(port)` | `[server] port` of `rt.toml` |
| `req.params`, `req.method`, `req.ip`, `req.path`, `req.hostname` | `ctx.params`, `ctx.method`, `ctx.ip`, `ctx.url` |
| `req.query.x`, `req.headers.x`, `req.get("x")`, `req.cookies.x` | `ctx.url.searchParams`, `ctx.headers`, `ctx.cookies` |
| `req.body as T`, or a variable with a type | `await ctx.body<T>()`, which validates it |
| `res.json`, `res.status(n).json`, `res.send`, `res.end`, `res.sendStatus`, `res.redirect` | `return` of `ctx.json`, `ctx.html`, `ctx.status`, `ctx.redirect` |
| `res.set`, `res.header`, `res.setHeader`, `res.cookie` before the answer | `ctx.header`, `ctx.cookies.set` |
| `next()` in a step, `next(error)` | `return next()`, `throw error` |

These parts are left:

- a handler with a path that ends without an answer, one that does something after its answer, and one that gives `req` or
  `res` to another function or uses a member of theirs that is not in the table;
- a body without a type, and `res.send` of a value whose type is not written there;
- a step after a route of its folder, which Express runs only for the routes that follow;
- a step that reads `req.params`, or that adds a member to `req`;
- a function that other code calls too;
- two routes that give two names to the parameter of one place, and a second handler for a method and a path;
- the patterns that no file name has, such as `/a(b)?`, and `all`;
- a router that no application mounts.

Where `/users/:id` and `/users/new` both take a path, Express chooses the one that the program wrote first and rt the one
without parameters.

## Next.js with the App Router

The program is read from the files of `app/`, which may be in `src/`. The other files go to `src/`, with their imports
changed, also those that start with `@/`.

| Next.js | rt |
|---------|----|
| `app/users/[id]/page.tsx` | `src/routes/users/[id]/index.tsx` |
| `app/docs/[...path]/page.tsx` | `src/routes/docs/[...path].tsx` |
| `app/docs/[[...path]]/page.tsx` | `src/routes/docs/[[...path]].tsx` |
| `app/(shop)/layout.tsx` | `src/routes/(shop)/_layout.tsx` |
| `template.tsx`, `loading.tsx` | `_template.tsx`, `_loading.tsx` |
| `app/@team/page.tsx`, `default.tsx` | `src/routes/@team/index.tsx`, `_default.tsx` |
| `not-found.tsx`, `forbidden.tsx`, `unauthorized.tsx` | `_not-found.tsx`, `_forbidden.tsx`, `_unauthorized.tsx` |
| `app/api/users/route.ts` | `src/routes/api/users/index.ts` |
| `middleware.ts` | `src/middleware.ts`, when it has no `config` |
| any other file of `app/` | the same path in `src/app/`, because each file of `src/routes/` is a route |
| the parameters `request` and `{ params }` of a route, the props `params` and `searchParams` of a page | `ctx` |
| `await params`, `params.id` | `ctx.params`, `ctx.params.id` |
| `(await searchParams).q`, `const { q } = await searchParams` | `ctx.url.searchParams.get("q") ?? undefined` |
| `(await request.json()) as T`, or a variable with a type | `await ctx.body<T>()`, which validates it |
| `request.nextUrl`, `request.headers`, `request.method`, the rest of `request` | `ctx.url`, `ctx.headers`, `ctx.method`, `ctx.req` |
| `cookies()` and `headers()` of a route, a page or an action | `ctx.cookies`, `ctx.headers` |
| `NextResponse.json`, `NextResponse.redirect`, `NextResponse.next` | `ctx.json`, `ctx.redirect`, `next()` |
| `notFound()` | `throw new HttpError(404, …)` |
| `redirect(url)` in a route, in an action | `return ctx.redirect(url, 307)`, `redirect(url)` of `rt:http` |
| `metadata`, `generateMetadata` | the same, with the type `Metadata` of `rt:http` and `ctx` in place of the props |
| `revalidate = 60`, `revalidate = false` | `revalidate = "60s"`, `prerender = true` |
| `dynamic = "force-static"`, `dynamic = "force-dynamic"` | `prerender = true`, nothing |
| `runtime` | nothing |
| `generateStaticParams` | `paths`, with `prerender = true` |
| a file without code that the program imports, such as a `.css` | the same file, copied to where the import looks for it |
| a file that starts with `"use server"` | a file `.server.ts`, where each function that it exports is an `action` |
| the `FormData` of an action, when it is only read with `get` | the type of the input |
| `<form action={save}>` | `<Form action={save}>` |
| `<Link>`, `<Image>` | `<a>`, `<img>` |
| `charSet`, `defaultValue`, `defaultChecked`, `strokeWidth` and the like of a drawing | `charset`, `value`, `checked`, `stroke-width` |
| `dangerouslySetInnerHTML` | `unsafeHTML` |
| `key` | nothing: a list is written once in the server, and in an island `For` has it |
| `React.ReactNode` | `JSX.Element` |
| `process.env.NAME` | `env.get("NAME")` of `rt:config` |
| `revalidateTag`, `revalidatePath` | those of `rt:cache` |

A component of a file that starts with `"use client"` and that the file exports is an `island`:

| React | rt |
|-------|----|
| `const [count, setCount] = useState(0)`, `count` | `const [count, setCount] = signal(0)`, `count()` |
| `useMemo(f, […])`, a constant that reads the state | `computed(f)` |
| `useEffect(f, [])`, `useEffect(f, […])` | `onMount(f)`, `effect(f)` |
| `useCallback(f, […])` | `f` |
| `useRouter().push(url)` | `navigate(url)` |
| `onChange` of a field | `onInput` |

These parts are left:

- a body without a type, and a redirect whose address is not written there;
- a page that calls `redirect`, whose `loader` would do it in rt;
- an action with more than one argument;
- a component that returns earlier for some value of its state, because a component of rt runs once;
- a function that uses `document`, `window`, `localStorage` or another name of a browser, where `rt check` gives
  `strict::missing-library`;
- a name of the state that something else in the component has too;
- `useRef`, `useReducer`, `useActionState` and the other functions of React and of Next.js that are not in the tables;
- the other settings of a route, and a `generateStaticParams` with parameters;
- a middleware with `config`, which rt puts in the folder of its paths;
- a page with `"use client"`, and a hook that the project declares;
- a call to an action from an island, which rt makes with `useAction`;
- `error.tsx` and `global-error.tsx`, whose component gets `ctx` and the status in rt and no `reset`;
- intercepted routes (`(.)path`), and a slot whose name is not one of a prop, such as `@my-menu`.

## Next.js with the Pages Router

A project with a folder `pages/` is read in this way, besides its `app/` when it has one. The other files go to `src/`
with their imports changed. There a component with a state or with a handler such as `onClick` is an `island`, without
`"use client"`, as in the table of React above.

| Next.js | rt |
|---------|----|
| `pages/index.tsx`, `pages/books/[id].tsx` | `src/routes/index.tsx`, `src/routes/books/[id].tsx` |
| `pages/_app.tsx` | `src/routes/_template.tsx`, with `children` where it had `<Component {...pageProps} />` |
| `pages/_document.tsx` | `src/routes/_layout.tsx`; without it, one with the elements that Next.js writes |
| `pages/404.tsx` | `src/routes/_not-found.tsx` |
| any of them, when `app/layout.tsx` is there | the same in `src/routes/(pages)/`, inside that layout |
| `getServerSideProps` | `loader` |
| `getStaticProps`, also with `revalidate: 60` | `loader` and `prerender = true`, or `revalidate = "60s"` |
| `getStaticPaths` | `paths`, with the value of each `params` |
| `return { props }` | `return props` |
| `return { notFound: true }`, `return { redirect: { destination, permanent } }` | `throw new HttpError(404, …)`, `return ctx.redirect(destination, 307)`, or 308 |
| `context.params`, `resolvedUrl`, `res.setHeader(…)` | `ctx.params`, the path and the query of `ctx.url`, `ctx.header(…)` |
| `req.cookies.x`, `req.headers.x` | `ctx.cookies.get("x")`, `ctx.headers.get("x")` |
| `query.x`, also of `useRouter()` in a page | `ctx.params.x` when the route has it, or `ctx.url.searchParams.get("x")` |
| the props of a page | its prop `data`, with the same names inside |
| `<Head>` of `next/head`, with `<title>` and `<meta>` | `<Head>`, `<Title>` and `<Meta>` of `rt:ui` |
| `<Script>` | `<Script>` of `rt:ui` |
| `router.push(url)` in an island | `navigate(url)` |
| the handler of `pages/api/`, with `req` and `res` | a function of `ctx` for each method, as those of Express |

A handler of `pages/api/` answers in rt the methods that its code compares with `req.method`. One that does not look at
the method is the `POST` of its route when it reads the body, and its `GET` when it does not. A field of the query that
the code reads `as string` is an empty text when the address does not have it.

`fallback: false` of `getStaticPaths` answers with the page of the status 404 when the address is not in the list. In rt the
`loader` runs for that address, so it says there that the page does not exist.

These parts are left:

- `getInitialProps`, `pages/500.tsx` and `pages/_error.tsx`;
- a function of the data that returns something else than an object written there, or that sets `res.statusCode`;
- a `getStaticPaths` with the addresses as texts;
- a page whose own component has a state or a handler: move that part to a file of its own;
- an `_app.tsx` that reads `pageProps`, and a `_document.tsx` that is a class or that has an `app/layout.tsx` over it;
- the `config` of an API, and the languages of the routes (`locale`).

## Remix 2

The program is read from `app/root.tsx` and from the files of `app/routes/`, whose names say the address with dots. A
folder there is a route when it has a `route.tsx`. The other files go to `src/app/`, with their imports changed, also
those that start with `~/`.

| Remix | rt |
|-------|----|
| `app/root.tsx` | `src/routes/_layout.tsx` |
| `routes/_index.tsx`, `routes/books.$id.tsx` | `src/routes/index.tsx`, `src/routes/books/[id].tsx` |
| `routes/books.tsx`, when others go inside it | `src/routes/books/_layout.tsx`, and an empty `index.tsx` when there is no `books._index.tsx` |
| `routes/_auth.tsx`, `routes/_auth.login.tsx` | `src/routes/(auth)/_layout.tsx`, `src/routes/(auth)/login.tsx` |
| `routes/books_.new.tsx`, out of the layout of `books` | `src/routes/(books_)/books/new.tsx` |
| `routes/files.$.tsx`, `params["*"]` | `src/routes/files/[...splat].tsx`, `ctx.params.splat.join("/")` |
| `routes/api.books[.json].ts` | `src/routes/api/books.json.ts` |
| the `loader` of a page | the same, with `ctx` |
| the `loader` of a layout | a function of the file that the layout calls |
| the `loader` and the `action` of a route without a component | `GET` and `POST` |
| the `action` of a page, when it answers with a redirect | `POST` in the same file |
| `request`, `new URL(request.url)`, `params` | `ctx.req`, `ctx.url`, `ctx.params` |
| `(await request.json()) as T`, or a variable with a type | `await ctx.body<T>()`, which validates it |
| `json(value)` in the `loader` of a page, in another function of a route | the value, `ctx.json(value)` |
| `redirect(url)`, also after `throw` | `return ctx.redirect(url)` |
| `throw new Response(text, { status })`, `throw json(text, { status })` | `throw new HttpError(status, text)` |
| `invariant(params.id, …)` | nothing: a route has its parameters |
| `useLoaderData()` in the component of the route | the prop `data` |
| `useParams()`, `useLocation()`, `const [query] = useSearchParams()` in that component | `ctx.params`, `ctx.url`, `ctx.url.searchParams` |
| `meta` | `metadata`, or `generateMetadata` when it reads `params` |
| `links` | an import of each style sheet, and the other elements in the place of `<Links />` |
| `<Outlet />`, the component `Layout` of the root | `children`, the layout |
| `<Meta />`, `<Scripts />`, `<ScrollRestoration />`, `<LiveReload />` | nothing |
| `<Link to="/a">`, `<Form method="post">` | `<a href="/a">`, `<form method="post">` |
| `useNavigate()`, `navigate(url)` | `navigate(url)` of `rt:ui` |

A component with a state or with a handler such as `onClick` is an `island`, as in the table of React above. One that uses
such a component of its file, when the file does not export it, is an island too.

These parts are left:

- an `action` whose data go to the page, which rt gives with `formAction`, and one that looks at `request.method`;
- a `loader` that sets a status or headers for its page, and the one of a layout that redirects;
- a `meta` that reads the data of the `loader`, or with elements besides the title, the description and those of Open Graph
  called `og:title`, `og:description` and `og:url`;
- a link whose address does not start with `/` or with a scheme in the program, since Remix completes it with its route;
- a `NavLink`, and an `Outlet` with a `context`;
- the component of a route with a state or a handler: move that part to a file of its own;
- an optional part of an address, `($lang)`, and a part with a parameter and something else;
- `ErrorBoundary`, `headers`, `handle`, `shouldRevalidate`, `clientLoader`, `clientAction`, `HydrateFallback` and the files
  `entry.client.tsx` and `entry.server.tsx`;
- `useFetcher`, `useActionData`, `defer`, the sessions and the other functions of Remix that are not in the table.
