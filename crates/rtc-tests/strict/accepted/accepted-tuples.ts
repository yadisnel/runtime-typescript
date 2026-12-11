// milestone: M0
type Entry = [string, number];
type Optional = [string, number?];
type Rest = [string, ...number[]];

function sum(row: Rest): number {
  const [, ...values] = row;
  return values.reduce((a, b) => a + b, 0);
}

function main(): void {
  const entry: Entry = ["one", 1];
  const fixed: readonly [number, number] = [2, 3];
  const short: Optional = ["only"];
  const long: Optional = ["both", 7];
  console.log(entry[0], entry[1], fixed[0] + fixed[1]);
  console.log(short.length, long.length, long[1] ?? "absent", short[1] ?? "absent");
  console.log(sum(["total", 1, 2, 3, 4]));
}

main();
