+++
severity = "error"
summary = "The left side of an assignment is not something that holds a value."
help = "Assign to a variable, a property or an element."
+++

A call or a computed value cannot receive another. If you meant to compare, use `===`.

```ts wrong
let total = 1;
2 = total;
export { total };
```

```ts right
let total = 1;
total = 2;
export { total };
```
