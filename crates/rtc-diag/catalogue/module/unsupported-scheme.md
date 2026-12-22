+++
severity = "error"
summary = "The import uses a source rt does not have."
help = "Use a module of `rt:`, or a package of the registry."
+++

`node:`, `npm:`, `jsr:` and web addresses are the sources of other runtimes. The standard library covers files, HTTP, databases and time.

```ts wrong
import { basename } from "node:path";
export { basename };
```

```ts right
import { basename } from "./names";
export { basename };
// src/names.ts
export const basename = (path: string): string => path.slice(path.lastIndexOf("/") + 1);
```
