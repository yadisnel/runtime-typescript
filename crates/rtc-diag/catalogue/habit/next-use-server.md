+++
severity = "error"
summary = "The directive `\"use server\"` is written."
help = "Remove the directive and wrap the function in `action`, or in `query` when it only reads."
+++

A function the browser may call is declared with `action` or `query` of `rt:http`, which check its input before the function runs. A directive has no effect in rt.

```ts wrong
"use server";
export async function rename(name: string): Promise<string> {
  return name.trim();
}
```

```ts right
import { action } from "rt:http";
export const rename = action((_ctx, name: string) => name.trim());
```
