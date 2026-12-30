+++
severity = "error"
summary = "`useEffect` or `useLayoutEffect` of React is called."
help = "Use `effect`, which has no list of dependencies, or `onMount` for what runs once."
+++

An effect of `rt:ui` runs again when a signal it reads changes, so there is no list of dependencies to write. An effect with an empty list in React is `onMount` in rt. The function an effect returns cleans up, as in React. Both work in the browser, so the component is inside `island`.

```ts wrong
import { useEffect } from "react";
export function useLog(): void {
  useEffect(() => {
    console.log("mounted");
  }, []);
}
```

```ts right
import { island, onMount } from "rt:ui";
export const Log = island(() => {
  onMount(() => {
    console.log("mounted");
  });
  return "";
});
```
