// The iterators of arrays and sets know what they give to the functions of their members.
export const a = Iterator.from([0]).map((x) => x); export const b = [0].values().filter((x) => x > 1); export const c = new Set([1]).values().take(1).some((x) => x > 0);
function* g() { yield 0; } export const d = g().map((x) => x + 1).toArray(); export const e = Iterator.from([0]).flatMap((x) => [x]);
export const f = [0].keys().reduce((p, x) => p + x);
