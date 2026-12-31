+++
severity = "error"
summary = "`globalThis`, or a global that rt builds into the compiler, is used as a value."
help = "Name the global: `Math`, or `globalThis.Math`."
+++

The global scope of a program is fixed when it compiles, and its members have no place in memory with the shape of an object. `globalThis.Math` is the global `Math`, `"File" in globalThis` says whether rt has a global, and `typeof globalThis` is `"object"`. An alias, a loop over its keys or a key that only runs tell would need the object itself.

The same goes for `Array`, `Intl`, `JSON`, `Math`, `Object`, `Promise` and `console`: rt compiles each use of one of their members, and no object holds them. `Math.max`, `const { abs, max } = Math`, `value instanceof Promise` and `typeof JSON` compile. A constant that holds `Math` does not, nor does one that holds `structuredClone`, `setTimeout` or `setInterval`: write a function that calls them.

```ts wrong
const names = Object.keys(globalThis);
console.log(names.length);
```

```ts right
console.log("fetch" in globalThis, typeof globalThis.fetch);
```
