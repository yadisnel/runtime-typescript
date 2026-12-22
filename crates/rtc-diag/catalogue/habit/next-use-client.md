+++
severity = "error"
summary = "The directive `\"use client\"` is written."
help = "Remove the directive and put the component inside `island`."
+++

In rt, `island` marks each component that runs in the browser. The other components of the same file stay on the server. A directive has no effect in rt.

```ts wrong
"use client";
export const shown = 1;
```

```ts right
import { island } from "rt:ui";
export const Shown = island(() => "1");
```
