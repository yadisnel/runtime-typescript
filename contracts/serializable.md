# Contract: serializable types

Serializable: primitives, numeric types of `rt:num`, `decimal`, `bigint`, strings, arrays and tuples of serializable
values, object types and objects of classes whose fields are serializable, `Map` and `Set` and `rt:collections` types of
serializable values, `Date`, `URL`, `Uint8Array`, `null`, `undefined`, unions of serializable types.

The keys of a `Map` and the values of a `Set` are no objects, arrays or tuples: those collections find an object by its
address, which is another one in each process. `HashMap` and `HashSet` take them, by their value.

Not serializable: closures, promises, symbols, `unknown`, `object`, `Request`, `Response`, streams, sockets, `WeakRef`,
anything holding a native handle.

## The type of the result

| Result | What the program gets |
| --- | --- |
| Primitives, arrays, tuples, object types, `Map` and `Set`, and unions of them | The constant, with the read-only form of the type in every part: `number[][]` becomes `readonly (readonly number[])[]` and `Map<string, Set<number>>` becomes `ReadonlyMap<string, ReadonlySet<number>>` |
| One with an object of a class, a `Date`, a `Uint8Array` or another object of the library in any part | A copy in the heap, with the type of the closure. Each evaluation of the call gives another one |
