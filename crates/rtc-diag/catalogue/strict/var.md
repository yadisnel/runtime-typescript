+++
severity = "error"
summary = "A variable is declared with `var`."
help = "Use `let`, or `const` when it is not assigned again."
+++

A `var` belongs to the whole function and can be read before its line, with the value `undefined`. `let` and `const` belong to their block and reading them early is an error you see at once.

```ts wrong
var count = 0;
count += 1;
export { count };
```

```ts right
let count = 0;
count += 1;
export { count };
```
