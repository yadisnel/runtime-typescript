# Contract: habits of other frameworks

Each code recognizes a construct of another framework and says how to write it in rt. The suite
`crates/rtc-tests/habits/` has a program for each one, with its expected output and the program written in rt.

An import counts under any local name, and as a member of a default or namespace import (`React.useState`). A name the
module declares itself is not a habit.

| Code | What it recognizes | In rt |
| --- | --- | --- |
| `habit::drizzle-query` | A call of a function imported from `drizzle-orm` or one of its paths | A `sql` template |
| `habit::express-app` | A call of the default import of `express`, or of its `Router` | `serve` and `router` |
| `habit::express-handler` | A function whose first two parameters are `req` and `res`, or `request` and `response`, and that calls `json`, `send`, `status`, `sendStatus`, `render`, `end` or `redirect` on the second | A handler that takes `ctx` and returns a `Response` |
| `habit::fetch-any` | `any` as the type given to the result of `.json()`, in a declaration or a cast | `validate<T>(await response.json())` |
| `habit::knex-query` | A call of `knex`, the default or the named import | A `sql` template |
| `habit::next-data-fetching` | An export named `getServerSideProps`, `getStaticProps` or `getStaticPaths` | A `loader` export, with `prerender` and `paths` for static pages |
| `habit::next-import` | An import of `next` or of one of its paths, except those of the two codes below | `rt:http` and `rt:ui` |
| `habit::next-link` | An import of `next/link` | `Link` of `rt:ui` |
| `habit::next-navigation` | An import of `next/navigation` or `next/router` | The functions of the same names in `rt:ui`; `redirect` is in `rt:http` |
| `habit::next-use-cache` | The directive `"use cache"` | `cached` or `cachedComponent` |
| `habit::next-use-client` | The directive `"use client"` | `island` |
| `habit::next-use-server` | The directive `"use server"` | `action` or `query` |
| `habit::node-buffer` | A read of the global `Buffer`, or its import from `buffer` | `Bytes` of `rt:bytes` |
| `habit::node-fs` | An import of `fs` or `fs/promises`, with or without `node:` | `rt:fs` |
| `habit::node-process-env` | A read of `process.env` | `env.get` or `config` of `rt:config` |
| `habit::prisma-client` | `new` of the import `PrismaClient`, from `@prisma/client` or from the folder Prisma generates it in | A `sql` template |
| `habit::react-event-handler` | An `on…` attribute with a value in braces on an HTML element, in a module that imports `react` and does not call `island` | The component inside `island` |
| `habit::react-hook` | A call of a hook of `react` without a code of its own, such as `useRef`, `useMemo` or `useReducer` | `computed`, a signal or a variable of the component |
| `habit::react-use-context` | A call of `useContext` of `react` | `useContext` of `rt:ui` |
| `habit::react-use-effect` | A call of `useEffect` or `useLayoutEffect` of `react` | `effect` or `onMount` |
| `habit::react-use-state` | A call of `useState` of `react` | `signal`, whose value is read with a call |
| `habit::remix-import` | An import of a package that starts with `@remix-run/` | A `loader` that takes `ctx`, and `rt:ui` |
| `habit::zod-schema` | A call of a member of `z`, imported from `zod` | A type and `validate<T>` |

- The diagnostic covers the call, the import, the directive or the attribute; for `habit::express-handler` the two
  parameters, for `habit::next-data-fetching` the exported name and for `habit::fetch-any` the `any`.
- A construct inside another one of the same code gives no diagnostic of its own, so a chain of calls gives one.
- An import that gives a habit, or whose name does, does not give `module::not-declared`, `module::not-found` or
  `module::unsupported-scheme` too. The names `process` and `Buffer` of a habit do not give `type::unknown-name`, nor its
  `any` `strict::any`.
- `crates/rt-cli/tests/habits.rs` runs the suite. The programs in rt import modules of the standard library: a module
  that `std/` does not have whole is read from its declarations in `crates/rtc-tests/std/`, and a test compares them with
  the contracts that describe the module.
