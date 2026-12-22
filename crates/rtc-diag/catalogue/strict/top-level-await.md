+++
severity = "error"
summary = "`await` is used at the top of a module that other modules import."
help = "Move the `await` into a function that `src/main.ts` calls."
+++

A module that waits while it loads would stop all those that import it. `src/main.ts`, the scripts you run with `rt run` and the tests may wait at the top, because nothing imports them.

```ts wrong
// src/settings.ts
export const settings = await Promise.resolve(1);
// src/main.ts
import { settings } from "./settings";
console.log(settings);
```

```ts right
// src/settings.ts
export function load(): Promise<number> {
  return Promise.resolve(1);
}
// src/main.ts
import { load } from "./settings";
console.log(await load());
```
