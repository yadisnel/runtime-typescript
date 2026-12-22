+++
severity = "error"
summary = "The imported file is not of a kind rt compiles."
help = "Convert JavaScript files to TypeScript, and import JSON with `with { type: \"json\" }`."
+++

rt compiles `.ts`, `.tsx` and `.mts` files. JavaScript has no types to compile from.

```ts wrong
import { helper } from "./helper.js";
export { helper };
// src/helper.js
export const helper = 1;
```

```ts right
import { helper } from "./helper";
export { helper };
// src/helper.ts
export const helper = 1;
```
