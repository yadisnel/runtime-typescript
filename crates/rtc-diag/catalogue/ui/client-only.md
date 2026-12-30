+++
severity = "error"
summary = "This code works only in the browser, and no island has it."
help = "Move the code to a component that `island` wraps."
+++

The server renders each component once and sends its HTML. A handler such as `onClick`, an `effect`, an `onMount` or a
`Portal` has nothing to do there. The browser gets the code of the islands only: their components and the functions and
components that these use.

```ts wrong
import { effect } from "rt:ui";
export function Clock(): string {
  effect(() => console.log("shown"));
  return "12:00";
}
```

```ts right
import { effect, island } from "rt:ui";
export const Clock = island(() => {
  effect(() => console.log("shown"));
  return "12:00";
});
```
