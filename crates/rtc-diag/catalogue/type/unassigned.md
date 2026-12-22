+++
severity = "error"
summary = "A variable is read before it has a value."
help = "Give it a value when you declare it, or in every path before the read."
+++

The compiler follows the paths of the code. If one of them reaches the read without an assignment, it reports it.

```ts wrong
function first(found: boolean): number {
  let value: number;
  if (found) {
    value = 1;
  }
  return value;
}
export { first };
```

```ts right
function first(found: boolean): number {
  let value = 0;
  if (found) {
    value = 1;
  }
  return value;
}
export { first };
```
