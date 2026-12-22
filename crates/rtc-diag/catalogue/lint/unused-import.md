+++
severity = "error"
summary = "An import brings names that the module does not use."
help = "Remove the names; `rt fix` does it."
+++

The module that an import names is part of your program even if you use nothing from it: it runs when the program starts. If you want it only for that, write the import without names, as `import "./setup"`.

```ts wrong
// src/main.ts
import { one, two } from "./numbers";
export const three = one + 2;
export { two as other } from "./numbers";
// src/numbers.ts
export const one = 1;
export const two = 2;
```

```ts right
// src/main.ts
import { one } from "./numbers";
export const three = one + 2;
export { two as other } from "./numbers";
// src/numbers.ts
export const one = 1;
export const two = 2;
```
