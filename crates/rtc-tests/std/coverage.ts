// How many times each statement, function and way of a branch runs, in a build that counts them.
// @covers
export const limit = 3;
function size(value: number, step: number = 1): string {
  if (value > limit) return "large";
  if (value === 0) {
    return "none";
  } else {
    value += step;
  }
  return value > 2 && value !== 7 ? "middle" : "small";
}
const never = (text: string): string => text;
class Counter {
  #count: number = 0;
  constructor(readonly name: string) {}
  get count(): number {
    return this.#count;
  }
  add(): void {
    this.#count += 1;
  }
  lost(): string {
    return never(this.name);
  }
}
function kind(value: number): string {
  switch (value) {
    case 1:
    case 2:
      return "few";
    case 9:
      return "many";
  }
  return "other";
}
function* steps(count: number): Generator<number> {
  for (let at = 0; at < count; at += 1) yield at;
}
export async function run(): Promise<string> {
  const counter = new Counter("a");
  for (const at of [0, 1, 2, 5]) counter.add();
  const sizes = [0, 1, 2, 5].map((value) => size(value));
  await Promise.resolve();
  let found: string | null = null;
  for (const step of steps(2)) found ??= String(step);
  if (!(counter.count === 4) || sizes.length > 9) throw new Error("wrong");
  return [...sizes, kind(1), kind(2), kind(3), found ?? "nothing", size(6, 1)].join();
}
