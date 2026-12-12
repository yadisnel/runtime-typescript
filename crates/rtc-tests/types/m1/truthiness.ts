declare const n: number;
export const a = {} ? 1 : 2;
export const b = [] ? 1 : 2;
export const c = (() => 1) ? 1 : 2;
export const d = /x/ ? 1 : 2;
export const e = new Date() ? 1 : 2;
export const f = `t` ? 1 : 2;
export const g = null ? 1 : 2;
export const h = undefined ? 1 : 2;
export const i = 0 ? 1 : 2;
export const j = "" ? 1 : 2;
if ({}) {
}
while ([]) {
  break;
}
export const k = {} && n;
export const l = !{};
export const o = void n ? 1 : 2;
export const p = "text" || n;
do {
} while (null);
for (; undefined; ) {
}
