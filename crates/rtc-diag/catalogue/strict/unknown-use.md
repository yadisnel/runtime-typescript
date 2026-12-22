+++
severity = "error"
summary = "A value of type `unknown` is used before a guard gives it a type."
help = "Narrow it first with `typeof`, `Array.isArray`, `instanceof` or `in`."
+++

You can store an `unknown` value and pass it on. To read a field, call it or compute with it, check what it is. Inside the branch the value has the type you checked.

```ts wrong
const value: unknown = JSON.parse("[1, 2]");
console.log(value.length);
```

```ts right
const value: unknown = JSON.parse("[1, 2]");
console.log(Array.isArray(value) ? value.length : 0);
```
