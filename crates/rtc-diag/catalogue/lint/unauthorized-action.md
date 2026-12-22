+++
severity = "warning"
summary = "A server function reads the session and does not call `authorize`."
help = "Call `authorize` with the policy, the user and the resource before the work."
+++

The session says who is asking. Whether that person may touch this resource is another question, and without it anyone who has signed in can change the data of the others by sending another id.

```ts wrong
import { action } from "rt:http";
export const remove = action((ctx, id: string) => {
  if (ctx.state.user === null) {
    throw new Error("sign in first");
  }
  return id;
});
```

```ts right
import { authorize, policy } from "rt:auth";
import { action } from "rt:http";
const notes = policy<{ id: string }, string, "remove">({ remove: (user, owner) => user.id === owner });
export const remove = action(async (ctx, id: string) => {
  await authorize(notes, ctx.state.user, "remove", id);
  return id;
});
```
