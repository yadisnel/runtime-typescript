+++
severity = "error"
summary = "A route turns on draft mode for anyone."
help = "Check who asks before `enable()`: `authorize`, or a signature with `hmac.verify`."
+++

Draft mode shows what is not published yet and goes around every cache. If the route does not check who asks, anyone who finds its address sees the drafts and can load the server with pages that are not cached.

```ts wrong
import { draftMode } from "rt:cache";
import type { Ctx } from "rt:http";
export function GET(ctx: Ctx): string {
  draftMode(ctx).enable();
  return "drafts on";
}
```

```ts right
import { authorize, policy } from "rt:auth";
import { draftMode } from "rt:cache";
import type { Ctx } from "rt:http";
const site = policy<{ id: string }, string, "preview">({ preview: (user, editor) => user.id === editor });
export async function GET(ctx: Ctx): Promise<string> {
  await authorize(site, ctx.state.user, "preview", "editor");
  draftMode(ctx).enable();
  return "drafts on";
}
```
