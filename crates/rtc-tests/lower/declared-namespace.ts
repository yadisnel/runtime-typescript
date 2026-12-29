// A namespace that is only declared gives types and has no code.
declare namespace Shapes {
  interface Point {
    x: number;
    y: number;
  }
  type Name = "a" | "b";
}

export declare namespace Outer {
  type Pair = [Shapes.Name, number];
}

const point: Shapes.Point = { x: 1, y: 2 };
const pair: Outer.Pair = ["b", point.x + point.y];

export function run(): string {
  return `${pair[0]} ${pair[1]}`;
}
