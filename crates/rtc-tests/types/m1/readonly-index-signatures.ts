// A write through a readonly index signature is an error wherever it is written, unless the key names a property.
declare const list: ArrayLike<string>;
declare const at: number;
list[0] = "x"; list[at] = "x"; list[at] += "x";
declare const either: ArrayLike<string> | string[];
either[0] = "x";
interface Named extends ArrayLike<number> { own: number }
declare const named: Named;
named[0] = 1; named.own = 2; named["own"] = 1;
export function fill<T extends ArrayLike<string>>(values: T): void { values[0] = "x"; }
[list[0]] = ["x"];
({ a: list[1] } = { a: "x" });
for (list[2] of ["x"]) {}
declare const bytes: Uint8Array;
bytes[0] = 1; bytes[0] = "x"; bytes[at] += 1;
