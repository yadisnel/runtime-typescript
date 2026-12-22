// Literals against unions, repeated keys, keyof a class and what a constructor returns.
interface Thing { thunk: (str: string) => void; n?: number }
declare function test(thing: Thing): void;
test({ thunk: (s: string) => {}, thunk: (n: number) => {} });
test({ thunk: (n: number) => {}, thunk: (s: string) => {} });
const a: { x: number } = { x: "", x: 1 };
const b: { x: number } = { x: 1, x: "" };
type U = { key: "foo"; value: string } | { key: "bar"; value: number };
const c: U = { key: "foo", value: 3 };
const d: U = { value: 3, key: "foo" };
const e: U = { key: "foo", value: 3, z: 1 };
const f: U = { key: "foo" };
type S = { key: "foo"; value: string } | { key: "bar"; value: string };
const g: S = { key: "foo", value: 3 };
function h(): U { return { key: "bar", value: "" }; }
declare function i(u: U): void; i({ key: "foo", value: 3 });
type D = { k: "a"; o: { p: number } } | { k: "b"; q: string };
const j: D = { k: "a", o: { p: "" } };
const k: D = { k: "b", q: 1 };
type T3 = { key: "foo"; value: string } | { key: "bar"; value: number } | { key: "baz"; value: boolean };
const l: T3 = { key: "foo", value: 3 };
const m: T3 = { key: "foo", value: null };
class P { #x = 1; #m() { return 1; } y = 1; private z = 1; protected w = 1; use() { return this.#x + this.#m() + this.z; } }
const n: keyof P = "#x"; const o: keyof P = "#m"; const p: keyof P = "z"; const q: keyof P = "y";
class R { x = 1; constructor(c: boolean) { if (c) { return { x: "" }; } return { x: 1, y: 2 }; } }
new R(true);
