# First steps

You are going to make an HTTP API with a database, change it and build its executable. [Install rt](install.md) first.

## Make the project

```sh
rt new shop --template api
cd shop
rt dev
```

`rt dev` builds the project, runs it and does it again each time that you save a file. The program listens on port 3000,
and these requests keep an item and read it:

```sh
curl -X PUT localhost:3000/api/items/1 -H 'content-type: application/json' -d '{"name":"tea","units":2}'
curl localhost:3000/api/items/1
```

| File | What it has |
| --- | --- |
| `rt.toml` | The name of the project and its [settings](../contracts/manifest-schema.md) |
| `src/config.ts` | The settings of the application, and the database |
| `src/routes/` | The addresses: `src/routes/api/items/[id].ts` answers `/api/items/1` |
| `migrations/` | The files that make the tables |
| `tests/` | The tests |

## Read the body of a request

`src/routes/api/items/[id].ts` declares what an item is and asks for it:

```ts
interface NewItem {
  name: string & MinLength<1> & MaxLength<100>;
  units: i32 & Min<0>;
}

export async function PUT(ctx: Ctx<{ id: i32 }>): Promise<Response> {
  const { id } = ctx.params;
  const { name, units } = await ctx.body<NewItem>();
```

rt writes the validator of `NewItem` when it compiles. A body with an empty name, or with a text in `units`, gets a 400
that names the field, and your function does not go on.

## Add a route

The program can list the items too. Write `src/routes/api/items/index.ts`:

```ts
import type { Ctx } from "rt:http";
import { sql } from "rt:sql";

import "../../../config.ts";

interface Item {
  id: i32;
  name: string;
  units: i32;
}

export async function GET(ctx: Ctx): Promise<Response> {
  const items = await sql<Item>`select id, name, units from items order by id`;
  return ctx.json(items);
}
```

```sh
curl localhost:3000/api/items
```

## Change the tables

```sh
rt sql new add_price
```

This makes two empty files in `migrations/`, one for the change and one to undo it. The program applies the new ones when
it starts, before it answers.

## Test it

`testServer` runs the application inside the test, here with an empty database in memory. Write `tests/list.test.ts`:

```ts
import { expect, test, testServer } from "rt:test";

test("lists the items", async () => {
  const server = await testServer({ database: "memory" });
  const empty = await server.fetch("/api/items");
  expect(await empty.json()).toEqual([]);
  await server.close();
});
```

```sh
rt test
```

## Build the executable

```sh
rt build
./dist/shop
```

`dist/shop` is all that you copy to another machine with Linux and the same processor. The variable `PORT` changes its
port, and `APP_DATABASE` the file of the data. The `Dockerfile` of the project makes an image with only that file.

## What to read next

- [The language](language.md), for what rt does not accept from TypeScript.
- [`examples/rest-api`](../examples/rest-api) and [`examples/fullstack`](../examples/fullstack), which is an application
  with pages and accounts.
- [The reference of the modules](README.md).
