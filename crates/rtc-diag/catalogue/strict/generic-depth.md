+++
severity = "error"
summary = "A generic uses itself with a larger type each time."
help = "Give the recursion a type that does not grow."
+++

rt compiles a copy of a generic for each type. A function that calls itself with `T[]`, then `T[][]`, needs a new copy at every step and never ends. The limit is 64 levels.

```ts wrong
function wrap<T>(value: T, depth: number): unknown {
  return depth === 0 ? value : wrap([value], depth - 1);
}
export const wrapped = wrap(1, 3);
```

```ts right
function wrap(value: unknown[], depth: number): unknown[] {
  return depth === 0 ? value : wrap([value], depth - 1);
}
export const wrapped = wrap([1], 3);
```
