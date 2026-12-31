+++
severity = "error"
summary = "The result of a `comptime` call has a part that cannot be written in the executable."
help = "Return data: primitives, arrays, objects, `Map`, `Set`, `Date`, `URL` or `Uint8Array`."
+++

The build writes the result of a `comptime` call in the executable. Your program reads that data when it runs. A
function, a promise, a symbol, a `WeakRef` or an `unknown` value cannot be written. The error names the part of the
result with that type.

Return the data and write the functions that use it outside the call.

```ts wrong
const route = comptime(() => ({ path: "/", handler: () => "home" }));
export const text = route.handler();
```

```ts right
const route = comptime(() => ({ path: "/", name: "home" }));
export const text = route.name;
```
