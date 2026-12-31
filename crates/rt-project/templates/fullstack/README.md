# {{name}}

A web page and its HTTP API over a SQLite database, written in TypeScript and compiled by rt to one executable. The path
of each file of `src/routes/` is an address: `src/routes/index.tsx` is the first page, and `src/routes/api/items/[id].ts`
answers `/api/items/1`.

```sh
rt check   # find the errors without building
rt dev     # run the server and build it again when a file changes
rt test    # run the tests, each with an empty database in memory
rt build   # make the executable
```

`rt dev` serves the page in <http://localhost:3000>. Its form works without JavaScript.

The functions of `src/server/items.server.ts` read the items and add them. That file never goes to the browser. The only
code that does is `src/components/Counter.tsx`, whose buttons change the number of units.
`src/routes/_layout.tsx` is what every page has around it, and the executable carries the files of `assets/` that the
pages import.

The settings are in `src/config.ts`. The variable `APP_DATABASE` says which file has the data. The server makes the
tables with the files of `migrations/` before it answers. For the next change of the tables, `rt sql new <name>` makes
the empty files of a migration.
