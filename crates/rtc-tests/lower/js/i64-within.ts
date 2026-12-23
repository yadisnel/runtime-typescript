// No value leaves ±2^53: a count up to an `i32`, and an `i32` times 100.
function steps(count: i32): i32 {
  let taken: i32 = 0;
  for (let i: i64 = 0; i < count; i += 2) taken++;
  return taken;
}
function isOver(part: i32, limit: i32): boolean {
  const scaled: i64 = part;
  return scaled * 100 > limit;
}
export function run(): string {
  return `${steps(7)} ${isOver(2000000000, 5)} ${isOver(-1, 0)}`;
}
