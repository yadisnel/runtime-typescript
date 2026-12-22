+++
severity = "error"
summary = "No file has the path of the import."
help = "Check the path; the message lists the files it looked for."
+++

A relative path starts at the folder of the file that imports. rt tries the path with `.ts` and `.tsx`, and then an `index` file in a folder with that name.

```ts wrong
import { helper } from "./helpers";
export { helper };
// src/helper.ts
export const helper = 1;
```

```ts right
import { helper } from "./helper";
export { helper };
// src/helper.ts
export const helper = 1;
```
