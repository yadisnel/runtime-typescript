// `new Array(…)`: of its elements, or of a length that `fill` completes.

function thrown(make: () => unknown): string {
  try {
    make();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? `${error.name}: ${error.message}` : "other";
  }
}

function grid(width: number, height: number): string {
  const rows = new Array<string>(height).fill(".".repeat(width));
  rows[1] = "#".repeat(width);
  return rows.join("/");
}

export function run(): string {
  const none = new Array<number>();
  none.push(4);
  const counts = new Array<number>(4).fill(0);
  counts[2] = 5;
  const words: string[] = ["x"];
  const shared = new Array<number[]>(2).fill([]);
  shared[0]?.push(1);
  return [
    none.join(), new Array(1, 2, 3).join(), new Array("one").join(), new Array(...words).length, Array("a", "b").join(),
    Array<string>().length, counts.join(), grid(3, 2), shared.map((list) => list.length).join(),
    new Array(0).fill("a").length, thrown(() => new Array(-1).fill(0)), thrown(() => new Array(1.5).fill(0)),
    thrown(() => new Array(2 ** 32).fill(0)),
  ].join("|");
}
