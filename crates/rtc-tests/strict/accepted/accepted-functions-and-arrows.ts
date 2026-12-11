// milestone: M0
function square(x: number): number {
  return x * x;
}

const cube = (x: number): number => x * x * x;

function apply(f: (x: number) => number, values: number[]): number[] {
  return values.map(f);
}

function fact(n: number): number {
  return n <= 1 ? 1 : n * fact(n - 1);
}

function main(): void {
  console.log(apply(square, [1, 2, 3]).join(","));
  console.log(apply(cube, [1, 2, 3]).join(","));
  console.log(apply((x) => x + 1, [1, 2, 3]).join(","));
  console.log(fact(10));
}

main();
