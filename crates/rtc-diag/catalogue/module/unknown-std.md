+++
severity = "error"
summary = "The standard library has no module with that name."
help = "Pick one from the list in the message."
+++

The modules of the standard library start with `rt:`. A module can have parts, as in `rt:ui/jsx-runtime`.

```ts wrong
import { thing } from "rt:nothing";
export { thing };
```

```ts right
import { thing } from "./thing";
export { thing };
// src/thing.ts
export const thing = 1;
```
