+++
severity = "error"
summary = "A module of Remix is imported."
help = "Take `ctx` in the `loader`, return its data or `ctx.redirect(url)`, and take the data in the prop `data` of the page."
+++

The `loader` of a page has the same name in rt. It takes `ctx`, with the parameters, the address and the request. What it returns is the prop `data` of the page. The code covers every package that starts with `@remix-run/`.

```ts wrong
import { redirect } from "@remix-run/node";
export function loader(): Response {
  return redirect("/books");
}
```

```ts right
import type { Ctx } from "rt:http";
export function loader(ctx: Ctx): Response {
  return ctx.redirect("/books");
}
```
