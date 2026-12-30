+++
severity = "error"
summary = "A hook of React without a code of its own is called."
help = "Write `computed` for `useMemo`, a variable of the component for `useRef`, a signal for `useReducer`, and the function itself for `useCallback`."
+++

A component of rt runs once, so what it declares stays: a function or a variable needs no hook to keep it. `computed` of `rt:ui` calculates again when a signal that it reads changes, without a list of dependencies.

```ts wrong
import { useMemo } from "react";
export function useTotal(prices: number[]): number {
  return useMemo(() => prices.length * 2, [prices]);
}
```

```ts right
import { computed } from "rt:ui";
export function useTotal(prices: number[]): () => number {
  return computed(() => prices.length * 2);
}
```
