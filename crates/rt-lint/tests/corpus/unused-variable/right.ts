interface Item {
  id: number;
}
type Pair = { id: number; name: string; age: number };
const step = 1;
const _kept = 2;
export function sum(ignored: number, b: Item, c: number): number {
  return c + step;
}
export function rest({ id, ...others }: Pair): { name: string; age: number } {
  return others;
}
export function count(list: number[]): number {
  let at = 0;
  let sum = 0;
  while (at < list.length) {
    sum += at++;
  }
  return sum;
}
export function assigned(pair: Pair): string {
  let name = "";
  ({ name } = pair);
  return name;
}
export class Point {
  constructor(private x: number, readonly y: number) {}
  far(): number {
    return this.x + this.y;
  }
}
export const kind: typeof step = 1;
class Held {
  [Symbol.dispose](): void {}
}
export function once(): number {
  for (using held = new Held(); ; ) {
    return 1;
  }
}
interface Shape {
  side: number;
}
export default Shape;
