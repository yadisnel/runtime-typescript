+++
severity = "warning"
summary = "The code of the application writes with `console`."
help = "Write with `log` from `rt:log`: `log.info(\"text\", { id })`."
+++

In production you want each line with its level, its time and the request it belongs to. `rt:log` gives them. `console` is for `src/main.ts`, for the files of `scripts/` and for the tests.

```ts wrong
// src/main.ts
import { start } from "./start";
start();
// src/start.ts
export function start(): void {
  console.log("ready");
}
```

```ts right
// src/main.ts
import { start } from "./start";
console.log(start());
// src/start.ts
export function start(): string {
  return "ready";
}
```
