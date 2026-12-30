+++
severity = "error"
summary = "A handler takes a parameter that its route does not have, or of a type that no text gives."
help = "Use the names of the file and its folders, a list for `[...name]`, and types such as `string`, `i32` or `boolean`."
+++

The parameters of a route are the parts of its path in brackets: `users/[id].ts` has `id`, and `files/[...path].ts` has
`path`, the list of all the segments that are left.

The `generateMetadata` of a layout is for all the pages inside, so the parameters that some of them lack are optional in its
type, such as `id?: string`.

A path and a query are texts, so an object inside their types does not compile. The type that `ctx.query` is given follows the same rule.

The handler of `src/routes/users/[id].ts` takes `id` as a text here. With `id: i32`, a path whose segment is not a
number has no route:

```ts
import type { Ctx } from "rt:http";

export function GET(ctx: Ctx<{ id: string }>): Response {
  return ctx.text(ctx.params.id);
}
```
