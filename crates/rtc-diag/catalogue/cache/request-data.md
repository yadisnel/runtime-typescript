+++
severity = "error"
summary = "A cached function reads the request."
help = "Read it before the call and give the cached function what it needs as an argument, which is part of its key."
+++

The result of a function given to `cached` or to `cachedComponent` is kept for the requests that come after, so one that depends on the cookies, the headers or the query of a request would reach other people. The members of `Ctx` that read the request and `connection()` are errors in the cached function. They are errors too in the functions of the project that it calls.

```ts wrong
import { cached } from "rt:cache";
import type { Ctx } from "rt:http";

export function greeting(ctx: Ctx): Promise<string> {
  const greet = cached(() => `Hello, ${ctx.cookies.get("name") ?? "you"}`);
  return greet();
}
```

```ts right
import { cached } from "rt:cache";
import type { Ctx } from "rt:http";

const greet = cached((name: string) => `Hello, ${name}`);

export function greeting(ctx: Ctx): Promise<string> {
  return greet(ctx.cookies.get("name") ?? "you");
}
```
