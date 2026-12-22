+++
severity = "error"
summary = "Some code never runs."
help = "Remove it, or move it before the statement that leaves."
+++

The program leaves a block at a `return`, a `throw`, a `break` or a `continue`. It never reaches what comes after in the same block. The same happens after an `if` when both of its branches leave.

```ts wrong
export function size(n: number): number {
  return n * 2;
  n += 1;
}
```

```ts right
export function size(n: number): number {
  n += 1;
  return n * 2;
}
```
