+++
severity = "error"
summary = "`process.env` is read."
help = "Use `env.get(\"NAME\")` of `rt:config`, or `config` for a typed configuration."
+++

There is no `process` in rt. `env.get` gives a variable or `undefined`, and `env.require` fails when it is missing. `defineConfig` describes the whole configuration, which is checked when the program starts.

```ts wrong
export const port: string = process.env.PORT ?? "3000";
```

```ts right
import { env } from "rt:config";
export const port: string = env.get("PORT") ?? "3000";
```
