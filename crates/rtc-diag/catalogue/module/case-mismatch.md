+++
severity = "error"
summary = "The import and the file differ in capital letters."
help = "Write the path with the letters of the file's name."
+++

macOS and Windows would open the file and Linux would not, so the same project would compile on one machine and fail on another.

```ts wrong
import { helper } from "./Helper";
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
