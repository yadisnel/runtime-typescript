+++
severity = "error"
summary = "`globalThis` is used as a value."
help = "Name the global: `Math`, or `globalThis.Math`."
+++

The global scope of a program is fixed when it compiles, and its members have no place in memory with the shape of an object. `globalThis.Math` is the global `Math`, `"File" in globalThis` says whether rt has a global, and `typeof globalThis` is `"object"`. An alias, a loop over its keys or a key that only runs tell would need the object itself.

```ts wrong
const names = Object.keys(globalThis);
console.log(names.length);
```

```ts right
console.log("fetch" in globalThis, typeof globalThis.fetch);
```
