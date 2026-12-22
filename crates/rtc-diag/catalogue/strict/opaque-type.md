+++
severity = "error"
summary = "The types `Function`, `Object` and `{}` say nothing about a value."
help = "Write the function type or the object type, or use `unknown`."
+++

A value of type `Function` can be called with anything and returns anything, so the compiler cannot check the call or make it. Write the parameters and the result. When any value will do, `unknown` says so and asks for a guard before you use it.

```ts wrong
function call(f: Function): unknown {
  return f();
}
export { call };
```

```ts right
function call(f: () => unknown): unknown {
  return f();
}
export { call };
```
