// @filename: main.ts
let never: boolean;
let later: number;
function readNever(): boolean {
  return never;
}
function readLater(): number {
  return later;
}
later = 1;
interface Outer {
  inner: Inner;
}
interface Inner {
  size: number;
}
const box: Outer = { inner: { size: "big" } };
type Holder = Array<Missing>;
export { readNever, readLater, box };
export type { Holder };
// @filename: twice.ts
export default function first() {
  return 1;
}
export default function second() {
  return 2;
}
// @filename: mixed.ts
export default function one() {
  return 1;
}
export default { two: 2 };
