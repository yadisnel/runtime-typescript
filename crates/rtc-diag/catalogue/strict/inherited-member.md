+++
severity = "error"
summary = "An object has no method where its type declares one of `Object`."
help = "Write the method in the object or in its class."
+++

Every JavaScript object inherits `valueOf`, `hasOwnProperty`, `isPrototypeOf`, `propertyIsEnumerable`, `toString` and `toLocaleString` from `Object.prototype`, so TypeScript takes an object without a `valueOf` for a type that declares it. The objects of rt have no prototype, and there is no function to call or to read.

This error is given where the name is of a constant that holds an object literal or a new object. Behind any other name, the read throws a `TypeError` with the code `ERR_BAD_CAST`. `toString()` and `toLocaleString()` without arguments give the same text as in JavaScript, and `Object.hasOwn(value, name)` tells whether an object has a property.

```ts wrong
interface Priced {
  price: number;
  valueOf(): unknown;
}
const apple: Priced = { price: 2 };
export const value = apple.valueOf();
```

```ts right
interface Priced {
  price: number;
  valueOf(): unknown;
}
const apple: Priced = { price: 2, valueOf: () => 2 };
export const value = apple.valueOf();
```
