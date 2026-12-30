// divergence: JD-011
// The keys of a declared type go in the order of its declaration.

interface Point {
  x: number;
  y: number;
}

export function run(): string {
  const point: Point = { y: 1, x: 2 };
  return `${Object.keys(point).join()} ${JSON.stringify(point)}`;
}

console.log(run());
