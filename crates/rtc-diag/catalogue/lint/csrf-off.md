+++
severity = "error"
summary = "An action does not ask for its CSRF token."
help = "Remove `csrf: false`; `Form` and the client send the token by themselves."
+++

Without the token, a page of another site can send the form in the name of a person who has your site open. An endpoint that other programs call is a route with its own authentication.

```ts wrong
import { action } from "rt:http";
export const save = action(async (_ctx, name: string) => name, { csrf: false });
```

```ts right
import { action } from "rt:http";
export const save = action(async (_ctx, name: string) => name);
```
