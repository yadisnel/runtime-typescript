// What never returns has no end, and never has no properties to name.
function stop(): never { throw new Error("stop"); }
function spin(): never { for (;;) {} }
function ends(): never {}
function some(c: boolean): never { if (c) { throw new Error("c"); } }
function calls(): never { stop(); }
for (const name in stop()) { name.length; }
declare const count: number; for (const name in count) { name.length; }
for (const name in "text") { name.length; }
for (const [first] in { a: 1 }) { first; }
let part: number; for ({ length: part } in { a: 1 }) {}
export { spin, ends, some, calls };
