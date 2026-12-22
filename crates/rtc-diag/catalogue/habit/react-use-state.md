+++
severity = "error"
summary = "`useState` of React is called."
help = "Declare a signal, `const [count, setCount] = signal(0)`, and read its value with a call, `count()`."
+++

State in rt is a signal of `rt:ui`. `signal` gives a function that reads the value and one that changes it. A component runs once. When the value changes, only what reads the signal is updated.

```ts wrong
import { useState } from "react";
export function useCount(): number {
  const [count] = useState(0);
  return count;
}
```

```ts right
import { signal } from "rt:ui";
export function useCount(): number {
  const [count] = signal(0);
  return count();
}
```
