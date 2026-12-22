+++
severity = "error"
summary = "A path of the function ends without a value."
help = "Return a value at the end, or throw."
+++

The function declares a result. One of its branches reaches the closing brace without one. If that branch cannot happen, throw an error there.

```ts wrong
function sign(n: number): string {
  if (n > 0) {
    return "+";
  }
}
export { sign };
```

```ts right
function sign(n: number): string {
  if (n > 0) {
    return "+";
  }
  return "-";
}
export { sign };
```
