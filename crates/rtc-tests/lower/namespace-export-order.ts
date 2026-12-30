// A module that exports another one as a namespace runs after it, wherever the files are listed.
// @filename: main.ts
import { n } from "./m";
const s = n.f();
export function run(): string { return s; }
// @filename: k.ts
export const list: number[] = [];
list.push(7);
// @filename: n.ts
import { list } from "./k";
export function f(): string { return `${list.length}`; }
// @filename: m.ts
export * as n from "./n";
