+++
severity = "error"
summary = "A method that rt builds into its type is read without a call."
help = "Call it on its object: `list.slice(1)`, or write `(from: number) => list.slice(from)`."
+++

Strings, numbers, arrays, promises and functions have no class in a compiled program: each call of one of their methods is a direct call of its code, chosen by the type of the object. The generic methods of `Map` and `Set` are compiled once for each type of key. None of them is a function that a constant could hold, so `then`, `call`, `apply` and `bind` on one have nothing to work with. An arrow function that calls the method is a value. `Array.from(bytes)` makes an array of what `[].slice.call(bytes)` borrows the method for. The methods of the classes of the program can be read, and so can those of the objects of the typed arrays.

`Promise.resolve`, `Promise.all` and the other static methods of `Promise` make a promise of the class that they are called on, and `from` and `of` of a typed array do the same with their class. Read alone they have none, and JavaScript throws a `TypeError` when they run. Write `(value: number) => Promise.resolve(value)`.

```ts wrong
const bytes = new Uint8Array([1, 2, 3]);
console.log([].slice.call(bytes, 1).length);
```

```ts right
const bytes = new Uint8Array([1, 2, 3]);
console.log(Array.from(bytes).slice(1).length);
```
