+++
severity = "error"
summary = "A `case` runs into the next one."
help = "End it with `break`, `return` or `throw`."
+++

Cases with no code may share the code of the next. A case with code has to say where it ends.

```ts wrong
function name(n: number): string {
  let text = "";
  switch (n) {
    case 1:
      text = "one";
    default:
      text = "many";
  }
  return text;
}
export { name };
```

```ts right
function name(n: number): string {
  switch (n) {
    case 1:
      return "one";
    default:
      return "many";
  }
}
export { name };
```
