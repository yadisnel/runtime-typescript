+++
severity = "error"
summary = "The fields that a spread or a rest copies are not known."
help = "Give the parameters object types, and declare the type of the result. Of a class, write each static field: `{ unit: Shape.unit }`."
+++

A spread copies fields. rt has to know which ones. With type parameters that could be any object, it does not. With object types it does. A class has variables of its module as static fields, and no object with them, so `{ ...Shape }` and `const { unit, ...others } = Shape` have nothing to copy. The members of a `Map`, a `Date` or a `Headers` are of its class: `{ ...headers }` is an empty object in JavaScript, and TypeScript says that it has every method. Write `new Headers(headers)`.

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
