+++
severity = "error"
summary = "An import leaves the project's folder."
help = "Move the file into the project, or publish it as a package."
+++

A project compiles from its own files. A path with too many `../`, or a symbolic link to another place, would make it depend on what else is on the machine.

```ts wrong
import { helper } from "../../shared/helper";
export { helper };
```

```ts right
import { helper } from "./helper";
export { helper };
// src/helper.ts
export const helper = 1;
```
