+++
severity = "warning"
summary = "No module imports what this one exports."
help = "Remove the `export`, or the declaration if this module does not use it either."
+++

An export tells the reader that another module needs it. The rule looks at the modules of your application. The entry points are left out, because rt or the test runner reads their exports.

```ts wrong
// src/main.ts
import { one } from "./numbers";
export const next = one + 1;
// src/numbers.ts
export const one = 1;
export const two = 2;
```

```ts right
// src/main.ts
import { one } from "./numbers";
export const next = one + 1;
// src/numbers.ts
export const one = 1;
```
