+++
severity = "error"
summary = "The browser cannot run this part of an island."
help = "Export the island by a name, and use in it only what a browser has."
+++

The browser asks for the code of an island by the name of its export, so each island is an export of its module. The
code that an island reaches runs in the browser too: it cannot have a decorator, a `using` or a module of `rt:` that works
only on the server.

```ts wrong
import { island } from "rt:ui";
const Clock = island(() => "12:00");
export const clock = Clock({});
```

```ts right
import { island } from "rt:ui";
export const Clock = island(() => "12:00");
export const clock = Clock({});
```
