---
name: rt-add-route
description: Add an HTTP route to an rt project, that reads its parameters and its body as types. Use it when the task asks for an endpoint, a page address or a REST resource.
---

A file under `src/routes/` is a route, and its path is the address: `src/routes/orders/[id].ts` answers `/orders/7`. The
file exports a function for each method.

1. If `src/main.ts` exports an object with `fetch` by default, move what it answers to route files and take out that
   export. A project has either route files or a `fetch`, and `rt check` reports `route::two-applications` when it has both.

   ```ts src/main.ts
   export {};
   ```

2. Put the data and the rules in a module of their own, so a test can call them without a request.

   ```ts src/orders.ts
   interface Order {
     readonly id: i32;
     readonly product: string;
     readonly units: i32;
   }

   const orders: Order[] = [{ id: 1, product: "tea", units: 2 }];
   let last: i32 = 1;

   export function listed(product?: string): Order[] {
     return orders.filter((order) => product === undefined || order.product === product);
   }

   export function found(id: i32): Order | undefined {
     return orders.find((order) => order.id === id);
   }

   export function added(product: string, units: i32): Order {
     last += 1;
     const order: Order = { id: last, product, units };
     orders.push(order);
     return order;
   }
   ```

3. Write the route of the collection. `ctx.query<T>()` and `ctx.body<T>()` check what the client sends against the type.
   Anything else is answered with a 400 that has the reasons.

   ```ts src/routes/orders/index.ts
   import type { Ctx } from "rt:http";

   import { added, listed } from "../../orders.ts";

   interface Filter {
     readonly product?: string;
   }

   interface NewOrder {
     readonly product: string;
     readonly units: i32;
   }

   export function GET(ctx: Ctx): Response {
     return ctx.json(listed(ctx.query<Filter>().product));
   }

   export async function POST(ctx: Ctx): Promise<Response> {
     const { product, units } = await ctx.body<NewOrder>();
     return ctx.json(added(product, units), { status: 201 });
   }
   ```

4. Write the route of one element. The names in `Ctx<{ … }>` are those in brackets in the path of the file. A text that is
   not of the type of its parameter answers 404.

   ```ts src/routes/orders/[id].ts
   import { type Ctx, HttpError } from "rt:http";

   import { found } from "../../orders.ts";

   export function GET(ctx: Ctx<{ id: i32 }>): Response {
     const order = found(ctx.params.id);
     if (order === undefined) {
       throw new HttpError(404, `There is no order ${ctx.params.id}`);
     }
     return ctx.json(order);
   }
   ```

5. Test the functions of the module. A test that imports the default export of `src/main.ts` no longer compiles: write
   this one in its place.

   ```ts tests/main.test.ts
   import { expect, test } from "rt:test";

   import { added, found, listed } from "../src/orders.ts";

   test("an order that is added is found", () => {
     const { id } = added("coffee", 3);
     expect(found(id)?.units).toBe(3);
     expect(listed("coffee").length).toBe(1);
   });
   ```

6. Check it and run `rt test`. The tool `check` of `rt mcp` gives the same diagnostics as the first command.

   ```sh
   rt check
   rt lint src --deny-warnings
   rt fmt --check src
   ```

## Conventions

- A folder in parentheses is not in the address. The file `src/routes/(admin)/users.ts` answers `/users`.
- `[...path].ts` takes all the segments that are left, as a `string[]`.
- `middleware.ts` in a folder runs around the routes under it. Put there what several routes need, such as the session.
- Send errors with `throw new HttpError(status, message)`. The client reads the message of a 4xx. That of a 5xx goes only to the log.
