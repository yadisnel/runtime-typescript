// A chain that did not stop tells that every object it read is there, and names the same place as the plain read.
type U = { kind: "a"; x: number } | { kind: "b"; y: string };
declare const u: U | undefined;
declare const n: { a: { b?: number } | null; f?: () => number } | undefined;
declare const v: number | undefined;
if (u?.kind === "a") { u.x; }
if (u?.kind !== "a") { u.kind; } else { u.x; }
if (u?.kind === undefined) { u.kind; } else { u.kind; }
if (n?.a?.b) { n.a.b; }
if (n?.a?.b === v) { n.a; }
if (n?.a !== null) { n.a; }
if (n?.a != null) { n.a.b; }
if (typeof n?.a?.b === "number") { n.a.b; }
if (n?.f?.()) { n.f(); }
if (n?.a!) { n.a.b; }
if (!n?.a) { n.a; } else { n.a.b; }
if (n?.a instanceof Object) { n.a; }
if (n?.a && n.a.b) { n.a.b; }
switch (u?.kind) { case "a": u.x; break; default: u.kind; }
new Map([["", 0], ["hello", true]]);
new Set<number>([1, "a"]);
const at: [number, string][] = [[1, "a"], [2, 3]];
declare const ps: PromiseSettledResult<number>[];
const r = ps.map((result) => result.status === "fulfilled" ? [result.value, undefined] : [undefined, result.reason]);
async function k<T extends readonly unknown[]>(fn: () => T) {
  const promises = await Promise.allSettled(fn());
  const one = promises[0];
  if (one !== undefined && one.status === "fulfilled") { const s: string = one; one.value; }
}
const m = new Map([["", 0], ["hello", true]]);
const mm: string = m;
interface Obj { key: "value"; }
async function f(): Promise<void> {
  const o: Obj = await new Promise(resolve => resolve({ key: "value" }));
  const x = new Promise((resolve, reject) => { resolve({}); });
  const xs: string = x;
}
declare const link: { next: { kind: "a"; v: number } | { kind: "b" } } | undefined;
if (typeof link?.next !== "undefined") { link.next; }
if (typeof link?.next === "undefined") { link.next; }
if (link?.next.kind === "a") { link.next.v; }
if ("a" !== link?.next.kind) { link.next; }
if (link?.next === undefined) { link; } else { link.next; }
if ((link?.next)!) { link.next; }
if (link!.next) { link.next; }
declare const mm2: RegExpMatchArray | null;
if (mm2?.[0]) { mm2[0]; }
