+++
severity = "error"
summary = "A function gets more or fewer arguments than it takes."
help = "Pass the arguments the function declares."
+++

Optional parameters (`name?`) and those with a default can be left out. All others are needed.

```ts wrong
function add(a: number, b: number): number {
  return a + b;
}
export const total = add(1);
```

```ts right
function add(a: number, b: number): number {
  return a + b;
}
export const total = add(1, 2);
```
