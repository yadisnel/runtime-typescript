+++
severity = "error"
summary = "A handler takes a request and a response, as in Express or Node."
help = "Take one parameter, `ctx`, and return a `Response`: `return ctx.json(value)`."
+++

A handler of rt returns its answer. `ctx` has the request and its parameters, and `ctx.json`, `ctx.text` and `ctx.redirect` make the response. With a return value the compiler knows that every path of the handler answers once.

```ts wrong
interface Answer {
  json(value: { ok: boolean }): void;
}
export function show(req: Request, res: Answer): void {
  res.json({ ok: true });
}
```

```ts right
import type { Ctx } from "rt:http";
export function show(ctx: Ctx): Response {
  return ctx.json({ ok: true });
}
```
