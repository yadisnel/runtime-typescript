+++
severity = "error"
summary = "A text given to `route` is not the pattern of a route."
help = "Begin with `/`, and write each parameter as a whole segment: `/users/:id`, or `/files/*path` at the end for all the segments that are left."
+++

A pattern is a path whose segments are texts, parameters such as `:id` or, at the end, a catch-all such as `*path`. It has no
empty segment, so it does not end in `/`, and no parameter twice. Write a character as it is and not as a URL encodes it:
`/café`, without `%`. The runtime answers the paths under `/_rt/` and `/_a/` itself.

```ts wrong
import { route } from "rt:http";
export const user = route("users/:id", { GET: (ctx) => ctx.text(ctx.params.id) });
```

```ts right
import { route } from "rt:http";
export const user = route("/users/:id", { GET: (ctx) => ctx.text(ctx.params.id) });
```
