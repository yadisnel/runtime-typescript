---
name: rt-add-server-function
description: Add a function of the server that the pages of an rt project call with types, or other code of its server. Use it when the task asks for data that a page reads or for an action of a form or a button.
---

A `query` reads and an `action` changes something. A file whose name ends in `.server.ts` exports them, and rt gives each
one its address, checks its input against its type and protects the actions against requests of other sites.

1. If `src/main.ts` exports an object with `fetch` by default, move what it answers to route files and take out that
   export. A project has either route files or a `fetch`, and `rt check` reports `route::two-applications` when it has both.

   ```ts src/main.ts
   export {};
   ```

2. Write the functions. The first parameter is the context of the request and the second one is the input. `invalidates`
   says which queries the page asks for again after the action.

   ```ts src/tasks.server.ts
   import { HashMap } from "rt:collections";
   import { action, type Ctx, FnError, query } from "rt:http";

   interface Task {
     readonly id: i32;
     readonly text: string;
   }

   const tasks: Task[] = [];
   let last: i32 = 0;

   export const list = query((_: Ctx) => tasks);

   export const add = action(
     (_, { text }: { text: string }) => {
       if (text.trim() === "") {
         throw new FnError(400, "ERR_TASK_EMPTY", "The task has no text", {
           fields: new HashMap([["text", ["Write the task"]]]),
         });
       }
       last += 1;
       tasks.push({ id: last, text });
       return last;
     },
     { invalidates: [list] },
   );
   ```

3. Call them from other code of the server with `call`, which sends no request. An island imports the same function and
   calls it through the network.

   ```ts src/routes/index.ts
   import type { Ctx } from "rt:http";

   import { list } from "../tasks.server.ts";

   export async function GET(ctx: Ctx): Promise<Response> {
     return ctx.json(await list.call(ctx, undefined));
   }
   ```

4. Test them with a context that no server received. This test takes the place of the one of the old `fetch`.

   ```ts tests/main.test.ts
   import { Ctx } from "rt:http";
   import { expect, test } from "rt:test";

   import { add, list } from "../src/tasks.server.ts";

   test("a task is added", async () => {
     const ctx = Ctx.of(new Request("https://example.com/"), {});
     await add.call(ctx, { text: "Buy tea" });
     expect((await list.call(ctx, undefined)).map((task) => task.text)).toEqual(["Buy tea"]);
   });
   ```

5. Check it before you run `rt test`. The tool `check` of `rt mcp` gives the same diagnostics as the first command.

   ```sh
   rt check
   rt lint --deny-warnings
   rt fmt --check src tests
   ```

## Conventions

- Send only the fields that the page shows. The output of a function goes to the browser, also the fields that nobody reads.
- Check in the function who asks and what they may do. Its address is public, whatever the page shows.
- `throw new FnError(status, code, message)` for what the person can correct. Any other error is a 500 whose message goes
  only to the log.
- What does not have to end before the answer, such as an email, goes in a `task` of `rt:http`.
