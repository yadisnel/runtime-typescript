+++
severity = "error"
summary = "The import uses a source rt does not have."
help = "Use a module of `rt:`, or a package of the registry."
+++

`node:`, `npm:`, `jsr:` and web addresses are the sources of other runtimes. The standard library covers files, HTTP, databases and time.

```ts wrong
import { readFile } from "node:fs";
export { readFile };
```

```ts right
import { readFile } from "./files";
export { readFile };
// src/files.ts
export const readFile = 1;
```
