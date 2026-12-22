+++
severity = "error"
summary = "An experimental module is imported and the project has not turned them on."
help = "Add `rtx = true` under `[features]` in `rt.toml`."
+++

Modules that start with `rtx:` may change or disappear between versions. A project says that it accepts that.

```ts wrong
import { thing } from "rtx:thing";
export { thing };
```

```ts right
import { thing } from "./thing";
export { thing };
// src/thing.ts
export const thing = 1;
```
