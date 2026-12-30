// divergence: JD-011
// The keys of a copy of a value of a declared type go in the order of its declaration.

interface Point {
  x: number;
  y: number;
}

function copy(point: Point): Point {
  return { ...point };
}

export function run(): string {
  const point = copy({ y: 1, x: 2 });
  return `${Object.keys(point).join()} ${JSON.stringify(point)}`;
}

console.log(run());
