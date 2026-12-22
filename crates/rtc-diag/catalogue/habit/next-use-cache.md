+++
severity = "error"
summary = "The directive `\"use cache\"` is written."
help = "Remove the directive and wrap the function in `cached`, or the component in `cachedComponent`."
+++

`cached` and `cachedComponent` of `rt:cache` keep what a function returns, with its life and its tags as options. A directive has no effect in rt.

```ts wrong
"use cache";
export async function total(): Promise<number> {
  return 1;
}
```

```ts right
import { cached } from "rt:cache";
export const total = cached(async (): Promise<number> => 1, { life: "hours" });
```
