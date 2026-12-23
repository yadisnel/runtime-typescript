// The keys of a `WeakMap` and the values of a `WeakSet` are objects or symbols; the numbers of a typed array, numbers.
new WeakMap<string, number>();
const counts = new WeakMap<object, number>(); counts.set({}, 1); counts.set(1, 1);
new WeakSet<number>();
new WeakSet().add(1);
new WeakMap<object, string>([[{}, "a"]]);
new WeakMap<object>();
const told = new WeakMap([[{ a: 1 }, 2]]); told.get({ a: 2 }); told.get("a");
export const wrong: WeakKey = 1;
new Uint8Array(["a"]);
new Uint8Array({ length: 2, 0: 1, 1: "x" });
Uint8Array.from([true]);
declare function lengthOf(list: ArrayLike<number> | ArrayBuffer): void;
lengthOf({ length: 2, 0: 1, 1: "x" });
