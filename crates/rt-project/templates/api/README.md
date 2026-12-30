# {{name}}

An HTTP API with a SQLite database, written in TypeScript and compiled by rt to one executable. The path of
each file of `src/routes/` is an address, so `src/routes/api/items/[id].ts` answers `/api/items/1`.

```sh
rt check   # find the errors without building
rt dev     # run the server and build it again when a file changes
rt test    # run the tests, each with an empty database in memory
rt build   # make the executable
```

The first of these requests keeps an item. The second one reads it from the server that `rt dev` runs.

```sh
curl -X PUT localhost:8080/api/items/1 -H 'content-type: application/json' -d '{"name":"tea","units":2}'
curl localhost:8080/api/items/1
```

The settings are in `src/config.ts`. The variable `APP_DATABASE` says which file has the data. The server makes the
tables with the files of `migrations/` before it answers. For the next change of the tables, `rt sql new <name>` makes
the empty files of a migration.
