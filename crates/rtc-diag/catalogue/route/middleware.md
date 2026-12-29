+++
severity = "error"
summary = "A `middleware.ts` does not export by default a middleware that its folder can have."
help = "Export by default what `middleware` gives, or a list of them."
+++

The middleware of a folder goes around the handlers of its files, from `src/middleware.ts` to the innermost folder. The
state that it reads is what the ones outside it have set, so it cannot ask for a key that none of them sets.

This one, in `src/routes/panel/middleware.ts`, sets the user that the handlers of the folder read. A request without a
user goes to the page where people sign in:

```ts
import { middleware } from "rt:http";

export default middleware<object, { user: string }>((ctx, next) => {
  const user = ctx.cookies.get("user");
  if (user === undefined) {
    return ctx.redirect("/login");
  }
  ctx.set("user", user);
  return next();
});
```
