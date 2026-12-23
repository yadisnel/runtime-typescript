// @environment
// A literal that a branch of `?:` gives takes the native type of the other branch.
function between(start: i64, to: i64): i64 {
  const from = start < 0 ? 0 : start;
  return to - from;
}

function step(size: i32, wide: boolean): i32 {
  return (wide ? size : size > 9 ? 2 : -3) * 2;
}

export function run(): string {
  return `${between(-5, 7)} ${between(3, 7)} ${step(4, true)} ${step(4, false)} ${step(10, false)}`;
}
