// @filename: value.ts
export default 40 + 2;
// @filename: action.ts
export default function (by: number): number {
  return by * 2;
}
// @filename: named.ts
export default class Box {
  constructor(public size: number) {}
  grow(): number {
    return ++this.size;
  }
}
// @filename: main.ts
import value from "./value";
import action from "./action";
import Box from "./named";

export function run(): string {
  const box = new Box(value);
  return `${value} ${action(4)} ${box.grow()} ${box.size}`;
}
