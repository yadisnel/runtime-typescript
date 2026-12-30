+++
severity = "error"
summary = "A module of Next.js is imported."
help = "Import `Metadata`, `HttpError` and `redirect` from `rt:http`; write `<img>` for `Image`; read the headers and the cookies of a request in `ctx`."
+++

This code is for `next` and its paths, except `next/link`, `next/navigation` and `next/router`, which have their own. The types of a page and of a handler are in `rt:http`. A handler takes `ctx`, which has the request.

```ts wrong
import { NextResponse } from "next/server";
export function GET(): Response {
  return NextResponse.json({ ready: true });
}
```

```ts right
import type { Ctx } from "rt:http";
export function GET(ctx: Ctx): Response {
  return ctx.json({ ready: true });
}
```
