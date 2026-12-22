// A native value in the other places a number goes: conditions, unions, lists, fields and type parameters.
interface Size { width: u32; name: string }
function pick(value: u32 | string | undefined): string {
  if (value === undefined) return "none";
  return typeof value === "number" ? `n${value}` : value;
}
function widen(value: i32 | undefined): number | undefined {
  return value;
}
function first<T>(values: T[]): T | undefined {
  return values[0];
}
class Counter {
  count: i64 = 0;
  add(by: i32): i64 {
    this.count += by;
    this.count++;
    return this.count;
  }
}
export function run(): string {
  const words: u32[] = [4294967295, 1];
  const ints: i32[] = [-1, 1];
  const big: Size = { width: 3000000000, name: "a" };
  let total: i64 = 0;
  for (const word of words) total += word;
  const zero: i32 = 0;
  const counter = new Counter();
  counter.add(-5);
  let steps: u8 = 3;
  let down = "";
  while (steps) down += steps--;
  const at: i32 = 1;
  const held: number = big.width;
  return [
    `${words} ${ints} ${total} ${held} ${first(words)} ${first(ints)}`,
    `${pick(4000000000)} ${pick("text")} ${pick(undefined)} ${widen(-3)} ${widen(undefined)}`,
    `${zero ? "yes" : "no"} ${zero || 7} ${!zero} ${typeof zero} ${counter.add(10)} ${down} ${steps}`,
    `${words[at]} ${+zero} ${ints.length > at}`,
  ].join("\n");
}
