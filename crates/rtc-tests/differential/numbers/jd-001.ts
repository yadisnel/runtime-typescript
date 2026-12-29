// @environment
// divergence: JD-001
// Integers of 64 bits past 2^53 are exact.

export function run(): string {
  let big: i64 = 9007199254740992;
  big += 1;
  return String(big);
}

console.log(run());
