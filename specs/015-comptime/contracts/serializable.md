# Contract: serializable types

Serializable: primitives, numeric types of `rt:num`, `decimal`, `bigint`, strings, arrays and tuples of serializable
values, object types and objects of classes whose fields are serializable, `Map` and `Set` and `rt:collections` types of
serializable values, `Date`, `URL`, `Uint8Array`, `null`, `undefined`, unions of serializable types.

Not serializable: closures, promises, symbols, `unknown`, `object`, `Request`, `Response`, streams, sockets, `WeakRef`,
anything holding a native handle.
