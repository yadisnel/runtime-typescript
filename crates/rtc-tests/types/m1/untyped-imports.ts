// @filename: main.ts
import chosen, { annotated, grown, listed, never, other, unread } from "./lets";
import { here, renamed } from "./again";
export const a: string = listed;
export const b: string = other;
export const c: string = chosen;
export const d: string = never;
export const e: string = grown;
export const f: string = annotated;
export const g: string = here;
export const h: string = renamed;
export const i = listed;
export type Listed = typeof listed;
export function later(): string {
  return never;
}
// @filename: again.ts
export { other as renamed } from "./lets";
import { listed as here } from "./lets";
export { here };
// @filename: lets.ts
let listed;
listed = 1;
export { listed };
let renamed;
renamed = 1;
export { renamed as other };
let chosen;
chosen = 1;
export default chosen;
let never;
export { never };
let grown = [];
grown.push(1);
export { grown };
let annotated: number;
annotated = 1;
export { annotated };
let unread;
unread = 1;
export { unread };
export const own: string = listed;
