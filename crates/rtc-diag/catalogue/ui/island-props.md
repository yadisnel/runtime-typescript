+++
severity = "error"
summary = "An island has a prop that cannot travel to the browser."
help = "Pass data: primitives, arrays, objects, `Map`, `Set`, `Date`, `URL` or `Uint8Array`."
+++

The browser reads the props of an island from the page, where the server writes them. A function, a promise, an element
or an object with methods cannot be written there. The error names the prop with that type.

Write the function inside the component, whose code runs in the browser too.

```ts wrong
import { island } from "rt:ui";
export const Likes = island((props: { count: number; like: () => void }) => `${props.count}`);
```

```ts right
import { island } from "rt:ui";
export const Likes = island((props: { count: number }) => `${props.count}`);
```
