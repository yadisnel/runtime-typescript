+++
severity = "error"
summary = "Two files fit the same import."
help = "Rename one of the files, or write the extension in the import."
+++

For `./util`, both `util.ts` and `util/index.ts` would do. If rt chose one, you would not notice that the other is ignored.

```ts wrong
import { helper } from "./util";
export { helper };
// src/util.ts
export const helper = 1;
// src/util/index.ts
export const helper = 2;
```

```ts right
import { helper } from "./util";
export { helper };
// src/util.ts
export const helper = 1;
```
