// @environment
// A native number where the context expects another that holds it: what a function expression returns, and a field of an
// object given to a function with overloads (004 FR-003).

interface Range {
  readonly from: i32;
}

function applied(f: (value: i32) => number): number {
  return f(7) / 2;
}

async function awaited(f: (value: u8) => Promise<i64>): Promise<i64> {
  return (await f(200)) * 100_000_000_000;
}

const halved: (value: f32) => number = (value) => value;

function sorted(ranges: readonly Range[]): string {
  return [...ranges].sort((a, b) => a.from - b.from).map((range) => range.from).join(" ");
}

export async function run(): Promise<string> {
  const numbers: i32[] = [30, 4, 200];
  const found = numbers.map<number | undefined>((value) => {
    if (value > 100) {
      return undefined;
    }
    return value;
  });
  const size: i32 = 3;
  const squares = Array.from({ length: size }, (_, index) => index * index);
  return [
    sorted([{ from: 5 }, { from: -1 }, { from: 3 }]),
    numbers.toSorted((a, b) => b - a).join(" "),
    applied((value) => value),
    applied((value) => {
      return value > 3 ? value : 0.5;
    }),
    await awaited(async (value) => value),
    halved(0.5) / 4,
    found.map((value) => value === undefined ? "none" : value / 4).join(" "),
    squares.join(" "),
  ].join("\n");
}
