+++
severity = "error"
summary = "`==` or `!=` compares two values that are not `null` or `undefined`."
help = "Use `===` or `!==`."
+++

`==` converts its operands before it compares them, so `"3" == 3` is true. `===` compares them as they are. The only accepted use is `value == null`, which asks for `null` and `undefined` at once.

```ts wrong
function same(a: number, b: number): boolean {
  return a == b;
}
export { same };
```

```ts right
function same(a: number, b: number): boolean {
  return a === b;
}
export { same };
```
