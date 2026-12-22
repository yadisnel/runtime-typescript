+++
severity = "error"
summary = "An object is spread and the type of the result is not known."
help = "Give the parameters object types, and declare the type of the result."
+++

A spread copies fields. rt has to know which ones. With type parameters that could be any object, it does not. With object types it does.

```ts wrong
function merge<T, U>(a: T, b: U) {
  return { ...a, ...b };
}
export { merge };
```

```ts right
function merge(a: { x: number }, b: { y: number }): { x: number; y: number } {
  return { ...a, ...b };
}
export { merge };
```
