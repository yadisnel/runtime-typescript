// A `number` has every integer of 32 bits, so only what makes the text, which takes an `i64`, has marks.
function power(base: i32, times: i32): i32 {
  let result: i32 = 1;
  for (let i: i32 = 0; i < times; i++) result *= base;
  return result;
}
export function run(): string {
  return `${power(-3, 5)}`;
}
